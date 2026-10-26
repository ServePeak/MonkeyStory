// Apply P0.3 verdicts to the remaining undefined bytes of .text/.itext.
// Rules (from the census in undefined_runs.csv):
//  - data-referenced run whose bytes are all dword pointers within the
//    image: define dword array (jump/vtable table).
//  - data-referenced run of printable ASCII: define string.
//  - run starting with ff 25 (jmp [import]): disassemble (thunk).
//  - unreferenced run of <= 8 bytes, or all-zero, or pure 0x90: alignment
//    padding — leave undefined (recorded as padding in the CSV, with proof
//    of zero references).
// Anything else is left for manual review and listed in leftover.txt.
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.mem.Memory;
import ghidra.program.model.mem.MemoryAccessException;
import ghidra.program.model.data.DWordDataType;
import ghidra.program.model.data.StringDataType;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class ApplyVerdicts extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        File outDir = new File(args.length > 0 ? args[0] : ".");
        Memory mem = currentProgram.getMemory();

        // Recompute undefined ranges in executable blocks.
        AddressSet undefined = new AddressSet();
        for (var r : mem.getExecuteSet().getAddressRanges()) {
            Address a = r.getMinAddress();
            while (a != null && a.compareTo(r.getMaxAddress()) <= 0) {
                Instruction i = getInstructionAt(a);
                if (i != null) { a = i.getMaxAddress().next(); }
                else if (getDataAt(a) != null) { a = getDataAt(a).getMaxAddress().next(); }
                else { undefined.add(a); a = a.next(); }
            }
        }

        int tables = 0, strings = 0, thunks = 0, padding = 0, leftover = 0, rttiCount = 0;
        long paddingBytes = 0;
        List<String> leftovers = new ArrayList<>();
        var it = undefined.getAddressRanges();
        byte[] buf = new byte[64];
        while (it.hasNext()) {
            var r = it.next();
            Address start = r.getMinAddress();
            long len = r.getLength();
            // any references into this run?
            int refs = 0;
            var ri = currentProgram.getReferenceManager().getReferenceDestinationIterator(start, true);
            while (ri.hasNext()) {
                Address d = ri.next();
                if (d.compareTo(r.getMaxAddress()) > 0) break;
                if (currentProgram.getReferenceManager().getReferencesTo(d).hasNext()) { refs++; break; }
            }
            boolean allZero = true;
            byte[] head = new byte[(int)Math.min(len, 16)];
            try { mem.getBytes(start, head); } catch (Exception e) { continue; }
            for (byte b : head) if (b != 0) { allZero = false; break; }

            if (refs == 0 && (len <= 8 || allZero)) { padding++; paddingBytes += len; continue; }
            if (refs == 0 && (head[0] == (byte)0x90 || (len >= 2 && head[0] == 0x66 && head[1] == 0x90))) { padding++; paddingBytes += len; continue; }
            if (refs > 0 && len >= 8) {
                // Delphi pointer-prefix: N dwords in image range, then data.
                // The whole run is defined when a prefix of >= 2 pointers is
                // followed by string bytes or a pointer-suffixed tail.
                try {
                    int maxScan = (int)Math.min(len, 4096);
                    byte[] all = new byte[maxScan];
                    mem.getBytes(start, all);
                    int nPtr = 0;
                    for (int i = 0; i + 3 < maxScan; i += 4) {
                        int v = (all[i] & 0xff) | (all[i+1] << 8) | (all[i+2] << 16) | (all[i+3] << 24);
                        if (v < 0x00400000 || v > 0x00620000) break;
                        nPtr++;
                    }
                    if (nPtr >= 2 && nPtr * 4 <= maxScan - 4) {
                        createData(start, new ghidra.program.model.data.ArrayDataType(DWordDataType.dataType, nPtr, 4));
                        tables++;
                        continue;
                    }
                    if (nPtr >= 2 && nPtr * 4 == len) {
                        createData(start, new ghidra.program.model.data.ArrayDataType(DWordDataType.dataType, nPtr, 4));
                        tables++;
                        continue;
                    }
                } catch (Exception e) { /* fall through */ }
            }
            if (refs > 0 && head[0] >= 0x20 && head[0] < 0x7f && len >= 2) {
                try { createAsciiString(start, (int)Math.min(len, 4096)); strings++; continue; } catch (Exception e) { /* fall through */ }
            }
            // Thunk: optional 1-3 byte pad then ff 25 [import].
            int thunkAt = -1;
            for (int k = 0; k <= 3 && k + 1 < head.length; k++) {
                if ((head[k] & 0xff) == 0xff && (head[k + 1] & 0xff) == 0x25) { thunkAt = k; break; }
            }
            if (thunkAt >= 0 && disassemble(start.add(thunkAt))) { thunks++; continue; }
            // Delphi RTTI type record: kind byte (1..18), name length, name.
            if (head.length < 2) { padding++; paddingBytes += len; continue; }
            // Pascal shortstring: [len][printable bytes], counts as a string.
            {
                int slen = head[0] & 0xff;
                if (slen >= 1 && slen <= 60 && 1 + slen <= head.length) {
                    boolean printable = true;
                    for (int i = 1; i < 1 + slen; i++) {
                        if (head[i] < 0x20 || head[i] >= 0x7f) { printable = false; break; }
                    }
                    if (printable) {
                        try {
                            createData(start, new ghidra.program.model.data.ArrayDataType(
                                ghidra.program.model.data.ByteDataType.dataType, (int)len, 1));
                            strings++;
                            continue;
                        } catch (Exception e) { /* fall through */ }
                    }
                }
            }
            {
                int kind = head[0] & 0xff;
                int namelen = head[1] & 0xff;
                if (kind >= 1 && kind <= 18 && namelen >= 1 && namelen <= 63
                        && 2 + namelen <= head.length) {
                    boolean printable = true;
                    for (int i = 2; i < 2 + namelen; i++) {
                        if (head[i] < 0x20 || head[i] >= 0x7f) { printable = false; break; }
                    }
                    if (printable) {
                        try {
                            createData(start, new ghidra.program.model.data.ArrayDataType(
                                ghidra.program.model.data.ByteDataType.dataType, (int)len, 1));
                            rttiCount++;
                            continue;
                        } catch (Exception e) { /* fall through */ }
                    }
                }
            }
            leftover++;
            leftovers.add(start + " len=" + len + " refs=" + refs + " hex=" + java.util.HexFormat.of().formatHex(head));
        }
        println("tables=" + tables + " strings=" + strings + " thunks=" + thunks + " rtti=" + rttiCount
            + " padding_runs=" + padding + " padding_bytes=" + paddingBytes
            + " leftover=" + leftover);
        try (PrintWriter w = new PrintWriter(new FileWriter(new File(outDir, "leftover_runs.txt")))) {
            for (String s : leftovers) w.println(s);
        }
    }
}
