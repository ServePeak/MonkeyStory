// Give the 62 UNK_ references a verdict: disassemble those whose bytes
// are clearly code (matching the decompiled function's switch bodies),
// define dword arrays for the pointer tables, record the rest as data.
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Instruction;

public class UnkVerdicts extends GhidraScript {
    private static final String[] PTR_TABLES = { "004f1a6c", "004f1a74", "004f1a7c", "004f1a84", "004f1a8c" };
    private static final String[] CODE = {
        "0040ba97", "00416099", "004160ba", "004160d7", "004160f4", "00416119",
        "004161a3", "004161c0", "004162f3", "00416316", "00416335", "00416354",
        "004163f9", "00416415", "004167b8", "004167d9", "004167f6", "00416813",
        "00416835", "004168b5", "004168d2", "0042013c", "0042014c", "00420158",
        "004208b2", "00420969", "00420977", "004209b2", "004209c3", "004209df",
        "004209f7", "004209ff", "0048fafa", "004ba4f5", "004ba527", "004ba53d",
        "004ba54a", "004ba555", "004ba567", "004ba579", "004ba58b", "004ba59a",
        "004ba5bf", "004ba5d2", "004ba5dd", "004ba5f2", "004ba60c", "004ba619",
        "004ba624", "004ba636", "004ba648", "004ba65a", "004ba669", "004df3d4",
        "005325c4"
    };
    private static final String[] ASCII_DATA = { "0040bfad", "0040c285" };

    @Override
    public void run() throws Exception {
        int dis = 0, dwords = 0, ascii = 0;
        for (String s : CODE) {
            Address a = toAddr(Long.parseLong(s, 16));
            if (getInstructionAt(a) == null && disassemble(a)) dis++;
        }
        for (String s : PTR_TABLES) {
            Address a = toAddr(Long.parseLong(s, 16));
            if (getDataAt(a) == null) { createDWord(a); dwords++; }
        }
        for (String s : ASCII_DATA) {
            Address a = toAddr(Long.parseLong(s, 16));
            if (getDataAt(a) == null && getInstructionAt(a) == null) {
                try { createAsciiString(a); ascii++; } catch (Exception e) { println("ascii fail " + s); }
            }
        }
        println("disassembled: " + dis + ", dwords: " + dwords + ", ascii: " + ascii);
    }
}
