const c_maxPlayers = 5, c_playerTypeUser = 1, c_playerStatusActive = 1;
const IntToString = String;
const UMS_GetMappedPlayer = p => [0, 3, 1, 0, 4][p];
const PlayerType = () => c_playerTypeUser;
const PlayerStatus = q => q === 4 ? 0 : c_playerStatusActive;
const bank = {layerSeats48: 31, layeru1Prop: 0};
const journal = {"UMS.ui.9.4Prop": 8448};
const UMS_LoadInt = k => bank[k] || 0;
const DataTableValueExists = (_, k) => k in journal;
const DataTableGetInt = (_, k) => journal[k];
let checks = 0;
function expect(reuse) {
    if (UMSW55_Reusable("layer", 9) !== reuse) throw Error("wrong window lifetime");
    checks++;
}
const props = [0, 256, 8192, 8448];
for (let cycle = 0; cycle < 100; cycle++) {
    for (const saved of props) {
        bank.layeru2Prop = saved;
        for (const live of props) {
            // Player 2 now occupies seat 1. An unrelated property is replayable.
            journal["UMS.ui.9.1Prop"] = live | 16;
            expect((live & saved) === live);
            journal["UMS.ui.9.1Prop"] = saved;
            expect(true);
            // After replay, a new change on a different seat still invalidates reuse.
            journal["UMS.ui.9.3Prop"] = 256;
            expect(false);
            delete journal["UMS.ui.9.3Prop"];
        }
    }
}
checks;
