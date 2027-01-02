use super::*;

impl Member {
    fn address(&self) -> String {
        let base = binding_key(&self.field, "Control");
        let suffix = self.column.map_or(String::new(), |n| format!("+\"_{n}\""));
        format!("\"{base}_\"+IntToString(umsSeat103){suffix}")
    }
    fn native(&self) -> (&'static str, &'static str) {
        match self.kind {
            'P' => ("Panel", ""),
            'I' => ("Image", "TriggerDialogFrame/TriggerControlImageTemplate"),
            'L' => ("Label", "TriggerDialogFrame/TriggerControlLabelTemplate"),
            _ => unreachable!(),
        }
    }
}

impl Panel {
    // All allocations finish before any public cell is rebound. Relative
    // positions are resolved by the stock layout pass after registration.
    pub(in super::super) fn helper(&self, b: &Board) -> String {
        let key = b.key();
        let owner = &b.owner;
        let mirror = b.mirror();
        let width = b.width;
        let art = self.prefix + self.suffix;
        let sites = self.items.len();
        let draw = |range: std::ops::Range<usize>| {
            range.map(|i|format!(r#"
    if (!UMSF103_Member(umsKey103+"art{i}",umsId103,0,{i},0,c_triggerControlTypeImage,"","",umsPhase103)) {{ return false; }}"#)).collect::<String>()
        };
        let prefix = draw(0..self.prefix);
        let suffix = draw(self.prefix..art);
        let mut row = String::new();
        let mut bind = String::new();
        for (i, item) in self.items.iter().enumerate() {
            let actual = item.path("umsSeat103");
            let address = item.address();
            let relative = item
                .relative
                .map_or("\"\"".to_string(), |j| self.items[j].address());
            let (kind, template) = item.native();
            row += &format!(
                r#"
        if (!UMSF103_Member({address},umsId103,umsSeat103,{i},{actual},c_triggerControlType{kind},"{template}",{relative},umsPhase103)) {{ return false; }}"#
            );
            bind += &format!(
                r#"
        if (umsPhase103==3) {{
            if (umsEmpty103) {{ {actual}=c_invalidDialogControlId; }}
            else {{ {actual}=UMSF103_At(umsId103,umsSeat103,{i}); }}
        }}
        else if (umsEmpty103 && {actual}!=c_invalidDialogControlId) {{ return UMSF75_Error(umsKey103,umsPhase103,"unpublished row"); }}"#
            );
        }
        // A sparse second dimension also has never-written positions.
        // Do not turn them into images or leave future controls attached.
        for (field, size) in &self.sizes {
            for j in 0..*size {
                if self
                    .items
                    .iter()
                    .any(|m| m.field == *field && m.column == Some(j))
                {
                    continue;
                }
                let actual = field
                    .replace("[i0]", "[umsSeat103]")
                    .replace("[i1]", &format!("[{j}]"));
                bind += &format!(
                    r#"
        if (umsPhase103==3) {{ {actual}=c_invalidDialogControlId; }}
        else if ({actual}!=c_invalidDialogControlId) {{ return UMSF75_Error(umsKey103,umsPhase103,"unpublished column"); }}"#
                );
            }
        }
        format!(
            r#"bool UMSF103_Draw{key}(string umsKey103,int umsId103,string umsRows103,int umsPhase103) {{
    int umsSeat103;
    int umsN103=2;{prefix}
    while (umsN103<=StringLength(umsRows103)) {{
        umsSeat103=UMSF103_Seat(umsRows103,umsN103);{row}
        umsN103+=1;
    }}{suffix}
    return true;
}}

bool UMSF101_Board{key}(string umsKey103,int umsPhase103) {{
    int umsId103={owner};
    int umsSeat103=0;
    bool umsLive103=umsId103>0;
    bool umsEmpty103;
    string umsRows103=UMSF101_Rows(umsKey103,umsId103,umsPhase103);
    if (umsPhase103!=0) {{ umsLive103=UMS_LoadBool(umsKey103+"Live"); }}
    if (umsPhase103==3) {{
        if (umsId103!={mirror} || (umsId103>0 && (!DataTableValueExists(true,UMSW75_Panel(umsId103)+"rows101") ||
            DataTableValueExists(true,UMSW75_Panel(umsId103)+"bad103")))) {{
            return UMSF75_Error(umsKey103,umsPhase103,"foreign row window");
        }}
        umsId103=c_invalidDialogId;
        if (umsLive103) {{
            umsId103=UMSF49_ResolveWindow(umsKey103,0);
            if (umsId103<=0) {{ return false; }}
            DataTableSetString(true,UMSW75_Panel(umsId103)+"rows101",umsRows103);
        }}
    }}
    else if (!UMSF103_Window(umsKey103,umsId103,{mirror},umsPhase103,umsRows103,{width})) {{ return false; }}
    if (umsLive103 && !UMSF103_Draw{key}(umsKey103,umsId103,umsRows103,umsPhase103)) {{
        if (umsPhase103==3) {{
            UMSF103_Drop(umsId103,{width},{sites},{art});
            UMS_RegisterDialog(umsKey103,{owner});
        }}
        return false;
    }}
    if (umsPhase103==1) {{ return true; }}
    if (umsPhase103==3) {{
        UMSF103_Drop({owner},{width},{sites},{art});
        {owner}=umsId103;
        {mirror}=umsId103;
        if (!umsLive103) {{ UMS_RegisterDialog(umsKey103,0); }}
    }}
    while (umsSeat103<{width}) {{
        umsEmpty103=UMSF101_Row(umsRows103,umsSeat103)<0;{bind}
        umsSeat103+=1;
    }}
    return true;
}}"#
        )
    }
}
