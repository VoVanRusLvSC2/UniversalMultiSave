//! A session owns its QuickJS context. Only immutable, successful scalar
//! results cross session boundaries. No AST or JS handle is shared.
use crate::{deep_query, Engine, Failure, Scalar, MIB};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Changes to the host, VM dependency lock or build target invalidate all
/// entries. SDK and map changes invalidate only the queries that use them.
pub const HOST_REVISION: &str = env!("UMS_RECOVERY_REVISION");
type Key = [u8; 32];
const MEMORY_LIMIT: usize = 32 * MIB;
const DISK_THRESHOLD: usize = 16 * 1024;

pub trait Storage {
    fn read(&self, key: &str) -> Option<Vec<u8>>;
    fn write(&self, key: &str, value: &[u8]);
}
#[derive(Clone, Copy)]
pub enum Policy<'a> {
    Disabled,
    Memory,
    Persistent(&'a dyn Storage),
}

fn hash_part(state: &mut Sha256, tag: u8, bytes: &[u8]) {
    state.update([tag]);
    state.update((bytes.len() as u64).to_be_bytes());
    state.update(bytes);
}
fn key(bundle: &Key, name: &str, args: &[Scalar]) -> Key {
    let mut state = Sha256::new();
    state.update(bundle);
    hash_part(&mut state, 0, name.as_bytes());
    for arg in args {
        match arg {
            Scalar::Null => hash_part(&mut state, 1, &[]),
            Scalar::Boolean(v) => hash_part(&mut state, 2, &[*v as u8]),
            Scalar::Integer(v) => hash_part(&mut state, 3, &v.to_be_bytes()),
            Scalar::Number(v) => hash_part(&mut state, 4, &v.to_bits().to_be_bytes()),
            Scalar::Text(s) => hash_part(&mut state, 5, s.as_bytes()),
        }
    }
    state.finalize().into()
}

// Disk values are tagged explicitly. In particular a returned null is a
// cacheable value, whereas an exception or an incomplete payload is not.
fn encode(value: &Scalar) -> Vec<u8> {
    match value {
        Scalar::Null => vec![0],
        Scalar::Boolean(v) => vec![1, *v as u8],
        Scalar::Integer(v) => [&[2u8][..], &v.to_be_bytes()].concat(),
        Scalar::Number(v) => [&[3u8][..], &v.to_bits().to_be_bytes()].concat(),
        Scalar::Text(s) => [&[4u8][..], s.as_bytes()].concat(),
    }
}
fn decode(bytes: &[u8]) -> Option<Scalar> {
    Some(match bytes {
        [0] => Scalar::Null,
        [1, b @ 0..=1] => Scalar::Boolean(*b == 1),
        [2, rest @ ..] => Scalar::Integer(i32::from_be_bytes(rest.try_into().ok()?)),
        [3, rest @ ..] => Scalar::Number(f64::from_bits(u64::from_be_bytes(rest.try_into().ok()?))),
        [4, rest @ ..] => Scalar::Text(std::str::from_utf8(rest).ok()?.into()),
        _ => return None,
    })
}

#[derive(Default, Clone)]
pub struct Stats {
    pub calls: usize,
    pub disk_hits: usize,
    pub memory_hits: usize,
    pub entries: usize,
    pub bytes: usize,
    pub elapsed: HashMap<String, Duration>,
}
struct Entry {
    value: Scalar,
    cost: usize,
    last: u64,
}
#[derive(Default)]
struct Recent {
    entries: HashMap<Key, Entry>,
    age: BTreeMap<u64, Key>,
    clock: u64,
    stats: Stats,
}
impl Recent {
    fn fetch(&mut self, key: &Key) -> Option<Scalar> {
        let hit = self.entries.get_mut(key)?;
        self.age.remove(&hit.last);
        self.clock += 1;
        hit.last = self.clock;
        self.age.insert(hit.last, *key);
        self.stats.memory_hits += 1;
        Some(hit.value.clone())
    }
    fn remember(&mut self, key: Key, value: &Scalar, limit: usize) {
        let cost = 256
            + match value {
                Scalar::Text(s) => s.len(),
                _ => 8,
            };
        if cost > limit || self.entries.contains_key(&key) {
            return;
        }
        while self.stats.bytes + cost > limit {
            let (_, old) = self.age.pop_first().expect("nonempty eviction queue");
            self.stats.bytes -= self.entries.remove(&old).unwrap().cost;
        }
        self.clock += 1;
        self.age.insert(self.clock, key);
        self.entries.insert(
            key,
            Entry {
                value: value.clone(),
                cost,
                last: self.clock,
            },
        );
        self.stats.bytes += cost;
        self.stats.entries = self.entries.len();
    }
}

/// A compiler process shares this bounded cache between its tasks. The
/// mutex is never held while querying QuickJS or opening files.
#[derive(Default)]
pub struct Cache(Mutex<Recent>);
impl Cache {
    fn locked(&self) -> std::sync::MutexGuard<'_, Recent> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }
    pub fn reset(&self) {
        *self.locked() = Recent::default();
    }
    pub fn stats(&self) -> Stats {
        self.locked().stats.clone()
    }
}

pub struct Session {
    bundle: String,
    digest: Key,
    full: bool,
    memory: usize,
    stack: usize,
    modified: bool,
    context: Option<Engine>,
}
impl Session {
    pub fn new(bundle: String, full: bool) -> Self {
        Self {
            digest: Sha256::digest(bundle.as_bytes()).into(),
            bundle,
            full,
            memory: 384 * MIB,
            stack: MIB,
            modified: false,
            context: None,
        }
    }
    pub fn set_memory(&mut self, n: usize) {
        self.memory = n;
        if let Some(engine) = &mut self.context {
            engine.set_memory(n);
        }
    }
    pub fn set_stack(&mut self, n: usize) {
        self.stack = n;
    }
    pub fn active(&self) -> bool {
        self.context.is_some()
    }
    fn engine(&mut self) -> Result<&mut Engine, Failure> {
        if self.context.is_none() {
            self.context = Some(Engine::new(
                &self.bundle,
                self.full,
                self.memory,
                self.stack,
            )?);
        }
        Ok(self.context.as_mut().unwrap())
    }
    pub fn probe(&mut self, source: &str) -> Result<(Option<String>, Scalar), Failure> {
        self.modified = true;
        self.engine()?.probe(source)
    }
    fn invoke(&mut self, name: &str, args: &[Scalar]) -> Result<Scalar, Failure> {
        match self.engine()?.call(name, args) {
            Ok(value) => Ok(value),
            Err(err) => {
                // A failed analysis may have left temporary SDK globals.
                // Discard the realm before querying another source.
                self.context = None;
                match err {
                    Failure::Stack(_) => {
                        deep_query(&self.bundle, self.full, self.memory, name, args)
                    }
                    other => Err(other),
                }
            }
        }
    }
    /// A failed SDK call cannot pollute the next analysis. Retry only
    /// exhaustion of the shared worker. A successful null is a diagnostic.
    pub fn analyze(
        &mut self,
        cache: &Cache,
        policy: Policy<'_>,
        name: &str,
        args: &[Scalar],
    ) -> Result<Scalar, Failure> {
        // Never replay a probe in a fresh VM without its modifications.
        // Full sessions are already using the last allowed resource budget.
        if self.modified || self.full {
            return self.query(cache, policy, name, args);
        }
        let large = matches!(args.first(),Some(Scalar::Text(s)) if s.len()>=4*MIB && s.chars().count()>=4*MIB);
        if !large {
            let result = self.query(cache, policy, name, args);
            if !matches!(&result,Err(Failure::Query(msg)) if {
                let reason=msg.trim().to_ascii_lowercase();
                reason=="null" || reason.contains("out of memory") || reason.contains("interrupted")
            }) {
                return result;
            }
        }
        let mut isolated = Session::new(self.bundle.clone(), true);
        isolated.set_memory(768 * MIB);
        isolated.set_stack(self.stack);
        isolated.query(cache, policy, name, args)
    }
    pub fn query(
        &mut self,
        cache: &Cache,
        policy: Policy<'_>,
        name: &str,
        args: &[Scalar],
    ) -> Result<Scalar, Failure> {
        if self.modified || !name.starts_with("ums") {
            return self.engine()?.call(name, args);
        }
        if matches!(policy, Policy::Disabled) {
            return self.invoke(name, args);
        }
        let id = key(&self.digest, name, args);
        if let Some(hit) = cache.locked().fetch(&id) {
            return Ok(hit);
        }
        let disk=match policy{
            Policy::Persistent(store) if args.iter().any(|arg|matches!(arg,Scalar::Text(s) if s.len()>=DISK_THRESHOLD && s.chars().count()>=DISK_THRESHOLD))=>{
                use std::fmt::Write;
                let mut name=String::with_capacity(64);
                for b in id {write!(&mut name,"{b:02x}").unwrap();}
                if let Some(hit)=store.read(&name).as_deref().and_then(decode){
                    let mut recent=cache.locked();
                    recent.stats.disk_hits+=1;
                    recent.remember(id,&hit,MEMORY_LIMIT);
                    return Ok(hit);
                }
                Some((store,name))
            }
            _=>None,
        };
        let start = Instant::now();
        let value = self.invoke(name, args)?;
        let elapsed = start.elapsed();
        if let Some((store, name)) = disk {
            store.write(&name, &encode(&value));
        }
        let mut recent = cache.locked();
        recent.stats.calls += 1;
        *recent.stats.elapsed.entry(name.into()).or_default() += elapsed;
        recent.remember(id, &value, MEMORY_LIMIT);
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Files(RefCell<HashMap<String, Vec<u8>>>);
    impl Storage for Files {
        fn read(&self, key: &str) -> Option<Vec<u8>> {
            self.0.borrow().get(key).cloned()
        }
        fn write(&self, key: &str, value: &[u8]) {
            self.0.borrow_mut().insert(key.into(), value.to_vec());
        }
    }
    #[test]
    fn typed_values_include_argument_boundaries() {
        let values = [
            Scalar::Null,
            Scalar::Boolean(false),
            Scalar::Integer(0),
            Scalar::Number(-0.0),
            Scalar::Text("0".into()),
            Scalar::Text("⚙\0".into()),
        ];
        let k = |args: &[Scalar]| key(&[0; 32], "umsTest", args);
        let mut keys = std::collections::HashSet::new();
        for v in values {
            assert_eq!(decode(&encode(&v)), Some(v.clone()));
            assert!(keys.insert(k(&[v])));
        }
        assert_ne!(
            k(&[Scalar::Text("ab".into()), Scalar::Text("c".into())]),
            k(&[Scalar::Text("a".into()), Scalar::Text("bc".into())])
        );
        for bytes in [&[][..], &[2, 0], &[4, 255], &[1, 2], &[0, 0]] {
            assert_eq!(decode(bytes), None);
        }
    }
    #[test]
    fn recent_reads_evict_the_oldest_unused_result() {
        let mut cache = Recent::default();
        for i in 0..10 {
            cache.remember([i; 32], &Scalar::Integer(i as i32), 520);
        }
        assert_eq!(cache.stats.entries, 1);
        assert!(cache.stats.bytes <= 520);
        cache.remember([10; 32], &Scalar::Integer(10), 530);
        assert!(cache.fetch(&[9; 32]).is_some());
        cache.remember([11; 32], &Scalar::Integer(11), 530);
        assert!(cache.fetch(&[10; 32]).is_none());
        assert_eq!(cache.fetch(&[9; 32]), Some(Scalar::Integer(9)));
    }
    #[test]
    fn damaged_entries_retry_and_probes_cannot_poison_other_sessions() {
        let cache = Cache::default();
        let data = Files::default();
        let fresh = || {
            Session::new(
                "function umsT(a){if(a[0]=='!')throw null;return null;}".into(),
                false,
            )
        };
        let input = [Scalar::Text("a".repeat(20000))];
        let call = |s: &mut Session| s.query(&cache, Policy::Persistent(&data), "umsT", &input);
        let mut vm = fresh();
        assert_eq!(call(&mut vm), Ok(Scalar::Null));
        cache.reset();
        let mut next = fresh();
        assert_eq!(call(&mut next), Ok(Scalar::Null));
        assert!(!next.active());
        next.probe("umsT=()=>1").unwrap();
        assert_eq!(call(&mut next), Ok(Scalar::Integer(1)));
        assert_eq!(call(&mut vm), Ok(Scalar::Null));
        cache.reset();
        data.0.borrow_mut().values_mut().next().unwrap().clear();
        assert_eq!(call(&mut vm), Ok(Scalar::Null));
        assert_eq!(cache.stats().calls, 1);
        assert!(vm
            .query(&cache, Policy::Memory, "umsT", &[Scalar::Text("!".into())])
            .is_err());
        assert!(!vm.active());
        assert_eq!(cache.stats().entries, 1);
    }
}
