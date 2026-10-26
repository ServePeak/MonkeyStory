// 004cf33c is a pointer table (values 0x004cf6e4, 0x0042d430, ...), not
// code. Ghidra's orphan detection claimed it as a function and its
// decompile is empty ('incomplete'). Clear the function, define dwords.
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.symbol.SourceType;

public class Fix004cf33c extends GhidraScript {
    @Override
    public void run() throws Exception {
        Address a = toAddr(0x004cf33cL);
        var f = getFunctionAt(a);
        if (f != null) { removeFunction(f); println("removed function at 004cf33c"); }
        // Define as pointer table: count dwords until a non-pointer value
        var mem = currentProgram.getMemory();
        int n = 0;
        while (n < 64) {
            int v = mem.getInt(a.add(n * 4L));
            if (v < 0x00400000 || v > 0x00620000) break;
            n++;
        }
        println("defining " + n + " pointers at 004cf33c");
        for (int i = 0; i < n; i++) {
            createDWord(a.add(i * 4L));
        }
    }
}
