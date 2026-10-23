// Remove the functions this workspace created that do not hold plausible code,
// keep the ones that do, and rename anything that no longer belongs to a class
// vtable back to its FUN_ address.
//
// Three earlier passes could have created a function where none exists:
// SweepUndefined's prologue guesses, ApplyDelphiRtti's vtable slot enumeration
// (which over-counts slots for a class whose vtable is not adjacent to the next
// one, because the vtable and the following code share the executable section),
// and the disassembler mistaking a lone byte for a method. A function is
// plausible when its entry decodes and its decoded run reaches a terminator (or
// is itself a one-instruction stub).
//
//   postScript CleanJunk.java <out-dir>
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.symbol.SourceType;

import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class CleanJunk extends GhidraScript {

    boolean plausible(Address start) {
        Instruction ins = getInstructionAt(start);
        if (ins == null) {
            disassemble(start);
            ins = getInstructionAt(start);
        }
        if (ins == null) {
            return false;
        }
        long bytes = ins.getLength();
        if (ins.getFlowType().isTerminal()) {
            return true;
        }
        Address next = start.add(ins.getLength());
        for (int i = 0; i < 24 && bytes < 96; i++) {
            Instruction ni = getInstructionAt(next);
            if (ni == null) {
                disassemble(next);
                ni = getInstructionAt(next);
            }
            if (ni == null) {
                return false;
            }
            bytes += ni.getLength();
            if (ni.getFlowType().isTerminal()) {
                return true;
            }
            if (!ni.getFlowType().isFallthrough()) {
                return true;
            }
            next = next.add(ni.getLength());
        }
        return bytes >= 5;
    }

    @Override
    public void run() throws Exception {
        String out = getScriptArgs().length > 0 ? getScriptArgs()[0] : "/tmp";
        new File(out).mkdirs();
        PrintWriter log = new PrintWriter(new FileWriter(new File(out, "clean-junk.txt")));

        List<Function> suspects = new ArrayList<Function>();
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            String n = f.getName();
            if (f.isThunk() || f.isExternal()) {
                continue;
            }
            if (n.startsWith("swept_") || n.matches(".*__vmt[0-9]+")) {
                suspects.add(f);
            }
        }
        log.println("candidates to check: " + suspects.size());

        int kept = 0, removed = 0, renamedBack = 0;
        for (Function f : suspects) {
            Address at = f.getEntryPoint();
            boolean ok = plausible(at);
            if (ok) {
                kept++;
                long body = f.getBody() == null ? 0 : f.getBody().getNumAddresses();
                log.println(String.format("kept   %s %-28s %d bytes", at, f.getName(), body));
                continue;
            }
            String name = f.getName();
            if (name.startsWith("swept_")) {
                try {
                    removeFunction(f);
                    removed++;
                    log.println("removed " + at + " " + name + " (guess that is not code)");
                } catch (Throwable t) {
                    log.println("could not remove " + at + " " + t);
                }
            } else {
                try {
                    f.setName("FUN_" + Long.toHexString(at.getOffset()), SourceType.USER_DEFINED);
                    renamedBack++;
                    log.println("un-named " + at + " " + name + " -> FUN_ (slot is not code)");
                } catch (Throwable t) {
                    log.println("could not rename " + at + " " + t);
                }
            }
        }
        log.println("kept " + kept + ", removed " + removed + ", un-named " + renamedBack);

        int empty = 0;
        FunctionIterator fit2 = currentProgram.getFunctionManager().getFunctions(true);
        while (fit2.hasNext()) {
            Function f = fit2.next();
            if (f.isThunk() || f.isExternal()) {
                continue;
            }
            if (getInstructionAt(f.getEntryPoint()) == null) {
                empty++;
            }
        }
        log.println("functions with no instruction at entry, after the pass: " + empty);

        try {
            analyzeChanges(currentProgram);
            log.println("analysis completed");
        } catch (Throwable t) {
            log.println("analysis failed: " + t);
        }
        log.close();
        println("clean junk written to " + out + "/clean-junk.txt");
    }
}
