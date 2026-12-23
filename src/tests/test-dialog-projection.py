"""Only actions belonging to the reconstructed UI may run a second time."""
from ums_scenario.fields import dialog_templates

ctor = "DialogCreate(350,175,c_anchorCenter,-25,0,true);"
bind = "shop.window = DialogLastCreated();"
button = "DialogControlCreate(shop.window,c_triggerControlTypeButton);"
save = "shop.buy=DialogControlLastCreated();"
def project(code, args="", extra=""):
    return dialog_templates(extra + "void Build(" + args + ") {" + code + "}")

body = ctor + bind + button + save
recipe = project("int x; x=5; Reward(); gold-=100; " + body +
                 'DialogControlSetEnabled(shop.buy,PlayerGroupAll(),true); Pay();')["shop.window"]
assert "Reward" not in recipe and "gold" not in recipe and "Pay" not in recipe
assert button in recipe and "SetEnabled" in recipe
assert not project(body.replace("350","Reward()"))
assert not project(body.replace("350","x"),"int x")
assert not project("int x; x=Reward();"+body.replace("350","x"))
assert not project("int x; x=5; if(true){x=Reward();}"+body.replace("350","x"))
assert not project(body+"if(true){"+ctor+bind+"}")
assert not project(body,extra="int DialogControlCreate(int a,int b){ GiveGold(); return 1; }")
assert not project(body.replace("c_triggerControlTypeButton","Reward()"))
other = project(body+"DialogControlSetEnabled(other,PlayerGroupAll(),true);")["shop.window"]
assert "other" not in other
direct = project("panel="+ctor+"buy=DialogControlCreate(panel,1);DialogControlSetVisible(buy,PlayerGroupAll(),true);")
assert "SetVisible" in direct["panel"]
assert set(project(body+ctor+"next=DialogLastCreated();"))=={"shop.window","next"}
stale = "DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);"
result = project(ctor+bind+stale+button+save+stale)["shop.window"]
assert result.count("UMSX_Fade")==1 and "DialogControlFadeTransparency" not in result
loop = "int i;"+ctor+bind+"for(i=0;i<3;i+=1){"+button+"buy[i]=DialogControlLastCreated();}"
recipe = project(loop+"DialogControlSetVisible(buy[2],PlayerGroupAll(),true);")["shop.window"]
assert "buy[i]" in recipe and "buy[2]" in recipe
assert not project(loop.replace("i<3","i<Reward()"))
assert not project(loop.replace("i+=1","i+=0"))
assert not project(loop.replace("buy[i]","buy[Reward()]"))
assert not project(loop.replace("buy[i]","i"))
assert not project(loop.replace("buy[i]","Award();buy[i]"))
print("PASS Recovery projects owned dialog factories, constant loops and explicit control bindings")
