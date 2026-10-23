// Export a complete, greppable inventory of the current program, and optionally
// the decompiled C of every non-thunk function.
//
//   inventory : summary.txt, functions.csv, symbols.csv, strings.csv,
//               string_xrefs.csv, calls.csv, data.csv, namespaces.csv,
//               blocks.txt, imports.csv, entry.txt
//   decompile : decompiled/*.c plus decompiled/index.csv
//
//@category MonkeyStory
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.program.model.address.Address;
import ghidra.program.model.data.DataType;
import ghidra.program.model.listing.Data;
import ghidra.program.model.listing.DataIterator;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.Namespace;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;
import ghidra.program.model.symbol.Symbol;
import ghidra.program.model.symbol.SymbolIterator;
import ghidra.program.model.symbol.SymbolTable;

import java.io.BufferedWriter;
import java.io.File;
import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

public class ExportAll extends GhidraScript {

    static String q(String s) {
        if (s == null) {
            return "\"\"";
        }
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"') {
                b.append("\"\"");
            } else if (c == '\n') {
                b.append("\\n");
            } else if (c == '\r') {
                b.append("\\r");
            } else if (c == '\t') {
                b.append("\\t");
            } else if (c < 0x20 || c > 0x7e) {
                b.append(String.format("\\u%04x", (int) c));
            } else {
                b.append(c);
            }
        }
        return b.append('"').toString();
    }

    static String clean(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (Character.isLetterOrDigit(c) || c == '_' || c == '.' || c == '$' || c == '-') {
                b.append(c);
            } else {
                b.append('_');
            }
        }
        if (b.length() > 120) {
            return b.substring(0, 120);
        }
        return b.toString();
    }

    PrintWriter w(String dir, String name) throws Exception {
        return new PrintWriter(new BufferedWriter(new FileWriter(new File(dir, name)), 1 << 20));
    }

    @Override
    public void run() throws Exception {
        String[] a = getScriptArgs();
        String mode = a.length > 0 ? a[0] : "inventory";
        String out = a.length > 1 ? a[1] : "/tmp/ghidra_out";
        new File(out).mkdirs();
        if ("decompile".equals(mode)) {
            decompileAll(out);
        } else {
            inventory(out);
        }
    }

    void inventory(String out) throws Exception {
        Map<String, Integer> counts = new TreeMap<String, Integer>();

        // ---- memory blocks -------------------------------------------------
        PrintWriter bl = w(out, "blocks.txt");
        for (MemoryBlock b : currentProgram.getMemory().getBlocks()) {
            bl.println(String.format("%-12s %s-%s %10d r=%b w=%b x=%b init=%b vol=%b type=%s",
                    b.getName(), b.getStart(), b.getEnd(), b.getSize(), b.isRead(), b.isWrite(),
                    b.isExecute(), b.isInitialized(), b.isVolatile(), b.getType()));
        }
        bl.close();
        counts.put("blocks", currentProgram.getMemory().getBlocks().length);

        // ---- functions -----------------------------------------------------
        TreeMap<Long, String> functionLines = new TreeMap<Long, String>();
        Map<Long, String> functionNames = new HashMap<Long, String>();
        Map<Long, Function> byEntry = new HashMap<Long, Function>();
        int thunks = 0, externals = 0, nfunc = 0;
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            nfunc++;
            long ea = f.getEntryPoint().getOffset();
            String name = f.getName();
            String ns = f.getParentNamespace() == null ? "" : f.getParentNamespace().getName(true);
            byEntry.put(Long.valueOf(ea), f);
            functionNames.put(Long.valueOf(ea), name);
            if (f.isThunk()) {
                thunks++;
            }
            if (f.isExternal()) {
                externals++;
            }
            String proto = "";
            try {
                proto = f.getPrototypeString(true, false);
            } catch (Throwable t) {
                proto = "<" + t.getClass().getSimpleName() + ">";
            }
            String body = f.getBody() == null ? "0-0" : f.getBody().getMinAddress() + "-" + f.getBody().getMaxAddress();
            functionLines.put(Long.valueOf(ea), String.format("%s,%s,%s,%s,%s,%d,%d,%d,%b,%b,%b,%b,%s,%s",
                    f.getEntryPoint(), q(name), q(ns), q(f.getCallingConventionName()),
                    q(f.getSignatureSource() == null ? "" : f.getSignatureSource().toString()),
                    f.getParameterCount(), f.getBody() == null ? 0 : f.getBody().getNumAddresses(),
                    f.getStackFrame() == null ? 0 : f.getStackFrame().getFrameSize(),
                    f.isThunk(), f.isExternal(), f.hasVarArgs(), f.isInline(),
                    q(proto), q(body)));
        }
        PrintWriter fn = w(out, "functions.csv");
        fn.println("address,name,namespace,calling_convention,signature_source,params,body_bytes,frame_bytes,is_thunk,is_external,var_args,inline,prototype,body");
        for (Map.Entry<Long, String> e : functionLines.entrySet()) {
            fn.println(e.getValue());
        }
        fn.close();

        // ---- symbols -------------------------------------------------------
        int nsym = 0;
        PrintWriter sy = w(out, "symbols.csv");
        sy.println("address,type,name,namespace,primary,source");
        SymbolTable st = currentProgram.getSymbolTable();
        SymbolIterator sit = st.getAllSymbols(true);
        Map<String, Integer> nsCount = new TreeMap<String, Integer>();
        while (sit.hasNext()) {
            Symbol s = sit.next();
            nsym++;
            Namespace p = s.getParentNamespace();
            String nsn = p == null ? "" : p.getName(true);
            nsCount.put(nsn, Integer.valueOf(nsCount.containsKey(nsn) ? nsCount.get(nsn).intValue() + 1 : 1));
            sy.println(String.format("%s,%s,%s,%s,%b,%s", s.getAddress(), q(s.getSymbolType().toString()),
                    q(s.getName()), q(nsn), s.isPrimary(), s.getSource()));
        }
        sy.close();
        counts.put("symbols", nsym);

        PrintWriter nsf = w(out, "namespaces.csv");
        nsf.println("namespace,symbols");
        for (Map.Entry<String, Integer> e : nsCount.entrySet()) {
            nsf.println(q(e.getKey()) + "," + e.getValue());
        }
        nsf.close();

        // ---- strings and their callers -------------------------------------
        List<Address> stringAddrs = new ArrayList<Address>();
        PrintWriter ss = w(out, "strings.csv");
        ss.println("address,length,type,value");
        DataIterator dit = currentProgram.getListing().getDefinedData(true);
        int ndata = 0;
        PrintWriter dd = w(out, "data.csv");
        dd.println("address,type,length,name,value");
        while (dit.hasNext()) {
            Data d = dit.next();
            ndata++;
            DataType dt = d.getDataType();
            String v = "";
            try {
                Object o = d.getValue();
                v = o == null ? "" : o.toString();
            } catch (Throwable t) {
                v = "";
            }
            if (v.length() > 400) {
                v = v.substring(0, 400);
            }
            dd.println(String.format("%s,%s,%d,%s,%s", d.getAddress(), q(dt == null ? "?" : dt.getName()),
                    d.getLength(), q(d.getPathName()), q(v)));
            if (dt != null && "string".equals(dt.getName())) {
                String sv = "";
                try {
                    Object o = d.getValue();
                    sv = o == null ? "" : o.toString();
                } catch (Throwable t) {
                    sv = "";
                }
                stringAddrs.add(d.getAddress());
                ss.println(String.format("%s,%d,%s,%s", d.getAddress(), d.getLength(), q(dt.getName()), q(sv)));
            }
        }
        ss.close();
        dd.close();
        counts.put("defined_data", ndata);
        counts.put("strings", stringAddrs.size());

        PrintWriter sx = w(out, "string_xrefs.csv");
        sx.println("string_address,string,from_address,from_function,function_entry");
        for (Address sa : stringAddrs) {
            String sv;
            try {
                Object o = currentProgram.getListing().getDataAt(sa).getValue();
                sv = o == null ? "" : o.toString();
            } catch (Throwable t) {
                sv = "";
            }
            if (sv.length() > 160) {
                sv = sv.substring(0, 160);
            }
            ReferenceIterator rit = currentProgram.getReferenceManager().getReferencesTo(sa);
            while (rit.hasNext()) {
                Reference r = rit.next();
                Address from = r.getFromAddress();
                Function cf = currentProgram.getFunctionManager().getFunctionContaining(from);
                sx.println(String.format("%s,%s,%s,%s,%s", sa, q(sv), from,
                        q(cf == null ? "" : cf.getName()),
                        cf == null ? "" : cf.getEntryPoint().toString()));
            }
        }
        sx.close();

        // ---- call edges ----------------------------------------------------
        Map<String, Integer> edges = new TreeMap<String, Integer>();
        TreeMap<Long, Function> sorted = new TreeMap<Long, Function>(byEntry);
        for (Function f : sorted.values()) {
            if (f.isExternal() || f.getBody() == null) {
                continue;
            }
            long ea = f.getEntryPoint().getOffset();
            try {
                InstructionIterator iit = currentProgram.getListing().getInstructions(f.getBody(), true);
                while (iit.hasNext()) {
                    Instruction ins = iit.next();
                    if (!ins.getFlowType().isCall()) {
                        continue;
                    }
                    Reference[] rs = ins.getReferencesFrom();
                    for (int i = 0; i < rs.length; i++) {
                        if (!rs[i].getReferenceType().isCall() && !rs[i].getReferenceType().isJump()) {
                            continue;
                        }
                        Address to = rs[i].getToAddress();
                        Function tf = currentProgram.getFunctionManager().getFunctionContaining(to);
                        if (tf == null) {
                            continue;
                        }
                        String key = ea + "|" + tf.getEntryPoint().getOffset();
                        edges.put(key, Integer.valueOf(edges.containsKey(key) ? edges.get(key).intValue() + 1 : 1));
                    }
                }
            } catch (Throwable t) {
                // address sets can throw if they are huge; ignore that function
            }
        }
        PrintWriter ce = w(out, "calls.csv");
        ce.println("caller,caller_name,callee,callee_name,call_sites");
        for (Map.Entry<String, Integer> e : edges.entrySet()) {
            String[] k = e.getKey().split("\\|");
            long ca = Long.parseLong(k[0]);
            long ta = Long.parseLong(k[1]);
            Function cf2 = byEntry.get(Long.valueOf(ca));
            Function tf2 = byEntry.get(Long.valueOf(ta));
            ce.println(String.format("%s,%s,%s,%s,%d", stdAddr(ca), q(cf2 == null ? "?" : cf2.getName()),
                    stdAddr(ta), q(tf2 == null ? "?" : tf2.getName()), e.getValue()));
        }
        ce.close();
        counts.put("call_edges", edges.size());

        // ---- imports and entry point ---------------------------------------
        PrintWriter im = w(out, "imports.csv");
        im.println("address,name,namespace");
        SymbolIterator exts = st.getExternalSymbols();
        int nim = 0;
        while (exts.hasNext()) {
            Symbol s = exts.next();
            nim++;
            im.println(String.format("%s,%s,%s", s.getAddress(), q(s.getName()),
                    q(s.getParentNamespace() == null ? "" : s.getParentNamespace().getName(true))));
        }
        im.close();
        counts.put("imports", nim);

        PrintWriter et = w(out, "entry.txt");
        ghidra.program.model.address.AddressIterator eit = currentProgram.getSymbolTable().getExternalEntryPointIterator();
        while (eit.hasNext()) {
            Address ep = eit.next();
            Function f = currentProgram.getFunctionManager().getFunctionAt(ep);
            et.println(String.format("%s %s", ep, f == null ? "?" : f.getName()));
        }
        et.println("entry block point: " + currentProgram.getMemory().getExecuteSet().getMinAddress());
        et.println("image base: " + currentProgram.getImageBase());
        et.println("executable path: " + currentProgram.getExecutablePath());
        et.println("md5: " + currentProgram.getExecutableMD5());
        et.println("sha256: " + currentProgram.getExecutableSHA256());
        et.println("language: " + currentProgram.getLanguageID() + " compiler: "
                + currentProgram.getCompilerSpec().getCompilerSpecID());
        et.println("created: " + currentProgram.getCreationDate());
        et.close();

        PrintWriter su = w(out, "summary.txt");
        su.println("program: " + currentProgram.getName());
        for (Map.Entry<String, Integer> e : counts.entrySet()) {
            su.println(String.format("%-16s %d", e.getKey(), e.getValue()));
        }
        su.println(String.format("%-16s %d", "thunks", thunks));
        su.println(String.format("%-16s %d", "externals", externals));
        su.close();
        println("inventory written to " + out);
        for (Map.Entry<String, Integer> e : counts.entrySet()) {
            println(e.getKey() + " = " + e.getValue());
        }
    }

    static String stdAddr(long ea) {
        return String.format("0x%08x", ea);
    }

    void decompileAll(String out) throws Exception {
        File dir = new File(out, "decompiled");
        dir.mkdirs();
        DecompInterface dec = new DecompInterface();
        dec.toggleCCode(true);
        dec.toggleSyntaxTree(true);
        dec.setSimplificationStyle("decompile");
        if (!dec.openProgram(currentProgram)) {
            println("decompiler refused to open the program");
            return;
        }
        PrintWriter idx = w(out, "decompiled/index.csv");
        idx.println("address,name,file,chars,seconds,status");
        FunctionIterator fit = currentProgram.getFunctionManager().getFunctions(true);
        int n = 0, ok = 0, failed = 0, thunkSkipped = 0;
        while (fit.hasNext()) {
            if (monitor.isCancelled()) {
                break;
            }
            Function f = fit.next();
            n++;
            long ea = f.getEntryPoint().getOffset();
            if (f.isThunk() || f.isExternal()) {
                thunkSkipped++;
                continue;
            }
            String base = String.format("%08x", ea) + "_" + clean(f.getName());
            String file = "decompiled/" + base + ".c";
            long t0 = System.currentTimeMillis();
            String status = "ok";
            String c = null;
            try {
                DecompileResults res = dec.decompileFunction(f, 90, monitor);
                if (res != null && res.decompileCompleted() && res.getDecompiledFunction() != null) {
                    c = res.getDecompiledFunction().getC();
                } else {
                    status = "incomplete";
                }
            } catch (Throwable t) {
                status = "error:" + t.getClass().getSimpleName();
            }
            double secs = (System.currentTimeMillis() - t0) / 1000.0;
            if (c == null) {
                failed++;
                idx.println(String.format("%s,%s,%s,0,%.2f,%s", stdAddr(ea), q(f.getName()), q(file), secs, q(status)));
                continue;
            }
            ok++;
            PrintWriter fw = new PrintWriter(new BufferedWriter(new FileWriter(new File(out, file))));
            fw.println("// " + f.getName() + " @ " + stdAddr(ea) + "  (" + f.getPrototypeString(true, false) + ")");
            fw.println("// body " + (f.getBody() == null ? "?" : f.getBody().getMinAddress() + "-" + f.getBody().getMaxAddress())
                    + "  bytes " + (f.getBody() == null ? 0 : f.getBody().getNumAddresses()));
            fw.print(c);
            fw.close();
            idx.println(String.format("%s,%s,%s,%d,%.2f,%s", stdAddr(ea), q(f.getName()), q(file), c.length(), secs, q(status)));
            if (n % 500 == 0) {
                println("decompiled " + n + " functions (" + ok + " ok, " + failed + " failed)");
            }
        }
        idx.close();
        println("decompile pass: " + n + " functions, " + ok + " written, " + failed + " failed, "
                + thunkSkipped + " thunks/externals skipped");
    }
}
