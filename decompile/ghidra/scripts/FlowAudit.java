// Audit every control-flow reference against what the analysis believes is code.
//
// The call graph in calls.csv only contains edges whose target resolved to a
// function, so a function the analyser never created cannot appear in it. This
// walks all instructions instead, and classifies every call and jump target as:
//
//   resolved      the target is inside an analysed function
//   import        the target is an external/imported symbol
//   unresolved    the target is neither: either code the analysis missed, or a
//                 jump table or data reference
//
// Unresolved targets are reported with the bytes at the target and whether the
// target sits in an undefined run, which is what distinguishes "we missed a
// function" from "this is a computed jump into a table".
//
//   postScript FlowAudit.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressSet;
import ghidra.program.model.address.AddressSetView;
import ghidra.program.model.listing.Data;
import ghidra.program.model.listing.DataIterator;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.Reference;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class FlowAudit extends GhidraScript {

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();

        // Undefined runs inside executable blocks, to classify unresolved targets.
        AddressSet undefined = new AddressSet();
        for (MemoryBlock b : currentProgram.getMemory().getBlocks()) {
            if (!b.isExecute()) {
                continue;
            }
            AddressSetView set = new AddressSet(b.getStart(), b.getEnd());
            AddressSet covered = new AddressSet();
            InstructionIterator iit = currentProgram.getListing().getInstructions(set, true);
            while (iit.hasNext()) {
                Instruction i = iit.next();
                covered.addRange(i.getAddress(), i.getMaxAddress());
            }
            DataIterator dit = currentProgram.getListing().getDefinedData(set, true);
            while (dit.hasNext()) {
                Data d = dit.next();
                covered.addRange(d.getAddress(), d.getMaxAddress());
            }
            AddressSet und = new AddressSet(set);
            und.delete(covered);
            undefined.add(und);
        }

        long resolved = 0, imports = 0;
        int unresolved = 0;
        Map<String, Integer> byTarget = new HashMap<String, Integer>();
        Map<String, String> detail = new HashMap<String, String>();
        List<String> rows = new ArrayList<String>();

        InstructionIterator all = currentProgram.getListing().getInstructions(true);
        while (all.hasNext()) {
            if (monitor.isCancelled()) {
                break;
            }
            Instruction ins = all.next();
            if (!ins.getFlowType().isCall() && !ins.getFlowType().isJump()) {
                continue;
            }
            Function from = currentProgram.getFunctionManager().getFunctionContaining(ins.getAddress());
            String fromName = from == null ? "?" : from.getName();
            for (Reference r : ins.getReferencesFrom()) {
                if (!r.getReferenceType().isCall() && !r.getReferenceType().isJump()) {
                    continue;
                }
                Address to = r.getToAddress();
                if (to == null) {
                    continue;
                }
                if (to.isExternalAddress() || currentProgram.getSymbolTable().isExternalEntryPoint(to)) {
                    imports++;
                    continue;
                }
                if (currentProgram.getFunctionManager().getFunctionContaining(to) != null) {
                    resolved++;
                    continue;
                }
                unresolved++;
                String key = to.toString();
                Integer n = byTarget.get(key);
                byTarget.put(key, Integer.valueOf(n == null ? 1 : n.intValue() + 1));
                if (!detail.containsKey(key)) {
                    StringBuilder hex = new StringBuilder();
                    try {
                        byte[] buf = new byte[8];
                        int got = currentProgram.getMemory().getBytes(to, buf);
                        for (int i = 0; i < got; i++) {
                            hex.append(String.format("%02x", buf[i] & 0xff));
                        }
                    } catch (Throwable t) {
                        hex.append("?");
                    }
                    detail.put(key, String.format("%s inUndefinedRun=%b bytes=%s firstFrom=%s@%s",
                            to, undefined.contains(to), hex, fromName, ins.getAddress()));
                }
            }
        }

        List<String> keys = new ArrayList<String>(byTarget.keySet());
        Collections.sort(keys, (a, b) -> byTarget.get(b).compareTo(byTarget.get(a)));

        PrintWriter rep = new PrintWriter(new FileWriter(new File(out, "flow-audit.txt")));
        rep.println("control-flow references: resolved " + resolved + ", imports " + imports
                + ", unresolved " + unresolved);
        rep.println("distinct unresolved targets: " + keys.size());
        rep.println();
        rep.println("distinct target, references, detail");
        for (String k : keys) {
            rep.println(String.format("%-12s %6d  %s", k, byTarget.get(k), detail.get(k)));
        }
        rep.close();
        println("flow audit written to " + out + "/flow-audit.txt");
        println("resolved " + resolved + ", imports " + imports + ", unresolved " + unresolved
                + " across " + keys.size() + " distinct targets");
    }
}
