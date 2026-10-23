# GameMaker 8.1 GML Subsystem — MonkeyStory Runner

Static reverse-engineering evidence from `decompile/MonkeyStoryv400.pe.bin` (image base `0x400000`, `.text` VA=`0x1000`, file offset = VA − `0x400C00`). All addresses are VAs. No runtime oracle was available.

## §1 Parser / Compiler

**`CCode::Compile`** (`FUN_00543b38 @0x00543b38`, file `out/decompiled/00543b38_FUN_00543b38.c`) is the top-level entry. It allocates a `CCode` struct (96 B), sets `CCode[0x04]=type` (1=program, 2=expression, 3=constant), then calls:

1. **Lexing**: `FUN_00540ac4` wraps `FUN_00540874` (raw lexer) using `FUN_0053fa60` (keyword table) and `FUN_005400d0` (two-char operators) / `FUN_00540504` (one-char operators). A **token** is 3 ints × 4 B = 12 B: `{opcode, string_ptr, int_pos}`. Token emission writes through a pointer (`FUN_0053f804(opcode, str_operand, int_operand, &out_buf)`). Lexer returns −2 (`0xfffffffe`) on end-of-input and −1 (`0xffffffff`) on error.

2. **Parsing**: `FUN_00541100` dispatches on parsed token opcode: `0 && sub==0x6a` → `FUN_00540d00` (call), `0` → `FUN_00540dd8` (var ref), `1` → `FUN_00540e94` (number literal), `2` → `FUN_00541088` (string literal), else `FUN_00540c9c` (fallthrough). Each parsed node is 0x28 (40) bytes.

3. **Compiling**: `FUN_005432c4`/`FUN_005432fc` (compiler dispatch `FUN_00542ee8`) emits bytecode instructions. Instruction node dispatch by opcode: 6→`FUN_005412f4`, 0xb→`FUN_00542df0` (begin block), 0xd→`func_005425dc` (if), 0x10→`func_00542bb8` (while), 0x11→`func_00542c68` (do-until), 0x12→`func_00542a30` (for), 0x14→`func_00542d4c` (repeat), 0x1b→`FUN_005426d8` (switch), 0x15–0x17→passthrough (break/continue/exit), 0x18→`FUN_00542980` (with), 0x19→`FUN_00542560` (return), 0x1a→`FUN_005286b4` (case), 0x1c→`FUN_00542798` (default), 0x1d→`FUN_005422c8` (var), 0x1e→`FUN_00542414` (globalvar), 0x6c→skip (semicolon), default→`FUN_0054218c` (assignment). Trailing 0x6c opcodes (semicolons) are skipped after each node.

4. **Init & post-process**: `FUN_005439d0` initializes each 0x38-byte (56 B) bytecode instruction: `[0x00]=−1` (opcode sentinel), `[0x0a]=0`, `[0x0b]=0`, `[0x0c]=length`. `FUN_005436c4` post-processes compiled code (resolves relative jumps/labels).

A **bytecode instruction** is 56 B = 14 × int32. Key fields: `[0x00]`=opcode, `[0x04]`=sub-opcode/func_id, `[0x08]`=constant value (for literals), `[0x28]`=child_count, `[0x2c]`=child_ptr (array of 56-byte child entries, stride 0x38), `[0x30]`=source position.

**Keyword opcodes** (`FUN_0053fa60`): begin=0x0b, end=0x0c, if=0x0d, then=0x0e, else=0x0f, while=0x10, do=0x11, for=0x12, with=0x18, until=0x13, repeat=0x14, exit=0x15, return=0x19, break=0x16, continue=0x17, switch=0x1a, case=0x1b, default=0x1c, and=0xc9, or=0xca, not=0xcb, div=0xd6, mod=0xd7, xor=0xd8, var=0x1d, globalvar=0x1e.

**Operator opcodes**: two-char (`FUN_005400d0`): `:=`→0x65, `+=`→0x66, `-=`→0x67, `*=`→0x68, `/=`→0x69, `&&`→0xc9, `||`→0xca, `<=`→0xcd, `==`→0xce, `!=`→0xcf, `<>`→0xcf, `>=`→0xd0, `|=`→0x72, `&=`→0x73, `^=`→0x74, `<<`→0xdd, `>>`→0xde. One-char (`FUN_00540504`): `=`→0x65, `(`→0x6a, `)`→0x6b, `[`→0x6e, `]`→0x6f, `;`→0x6c, `:`→0x71, `,`→0x6d, `<`→0xcc, `>`→0xd1, `+`→0xd2, `-`→0xd3, `*`→0xd4, `/`→0xd5, `!`→0xcb, `.`→0x70, `|`→0xd9, `&`→0xda, `^`→0xdb, `~`→0xdc. Literals: number=opcode 1 (`FUN_0053f860`), string=opcode 2 (`FUN_0053f994`).

**Note**: 0x65 disambiguates by dispatch path — `=` assignment in statement dispatch (`FUN_005288ac`→`FUN_00527920`), `==` equality in binary expression dispatch (`FUN_005265a4`).

## §2 Value Model

**Value struct**: 24 bytes (0x18). `[0x00]`=type tag (0=real, 1=string), `[0x04]`=unused/reserved, `[0x08–0x0F]`=double, `[0x10–0x13]`=string pointer (PAnsiChar). Confirmed from `FUN_005265a4` (binary ops), `FUN_0052649c` (unary ops), `FUN_00526fc0` (arg buffer = 384 B = 16 × 24), `FUN_004a88d4` (var write), `FUN_004a8a30` (var read).

**Type-checking helper** `FUN_00525844` (`out/decompiled/00525844_FUN_00525844.c`): takes 2 Value* operands + error-message pointer. Returns −1 if either is a real (tag 0), −2 if either is a string (tag 1), 0 if both are same type. On mismatch, calls `FUN_0053ee54` with message `"Wrong type of arguments to +/−/*/÷/div/mod/&&/||/etc."` and returns −1.

## §3 Interpreter Dispatch

**Program entry**: `FUN_00528b3c(context[4], CCode*, out_value)` — resets `*PTR_DAT_0058f71c = 0` (execution error flag), sets up a 16-byte ExecContext (`[0x00]=self`, `[0x04]=other`, `[0x08]=error flag`, `[0x0c]=CCode ptr`), checks `*CCode[0x08]` (compiled flag — errors if not compiled: `"Internal Error: Executing non-compiled code."`), checks `context[0x00]` (`"Internal Error: Executing code for nil instance."`). Dispatches by `CCode[0x04]` type: type 2 → `FUN_0052786c` (expression), else `FUN_00528ae8` (program).

**Program interpreter** `FUN_00528ae8(param_1=context, param_2=CCode*, param_3=out_value)` — checks `*param_2 != −2` (instruction opcode field), `*param_2 == 1000` → calls `FUN_0052882c` (statement list) with child at `*param_2 + 0x28` (child_count) and child_ptr at `[0x2c]`. Otherwise `"This is not a program."` (error).

**Statement list** `FUN_0052882c`: reads child_count at `instr[0x28]`, child array at `instr[0x2c]`, dispatches each child (56-byte stride) via `FUN_005288ac`. Stops on first nonzero return.

**Statement dispatch** `FUN_005288ac` (opcode→handler):
| Opcode | Handler | Semantics |
|--------|---------|-----------|
| 0x10 | `FUN_00528018` | while |
| 0x11 | `FUN_00528108` | do-until |
| 0x12 | `FUN_005281f8` | for |
| 0x14 | `FUN_00527e24` | repeat |
| 0x15 | (inline) | exit → returns 0xfffffffe |
| 0x16 | (inline) | break → returns 0xfffffffd |
| 0x17 | (inline) | continue → returns 0xfffffffc |
| 0x18 | `FUN_00528358` | with |
| 0x19 | `FUN_00528874` | return: evaluates child expr, returns 0xfffffffe |
| 0x1a | `FUN_005286b4` | switch |
| 0x1b | (inline) | case (error if outside switch: `"Case encountered."`) |
| 0x1c | (inline) | default (error: `"Default encountered."`) |
| 0x1d | (inline) | var → returns 0 |
| 0x1e | `FUN_00528874` | globalvar |
| 0x65 | `FUN_00527920` | assignment |
| 6 | `FUN_00526fc0` | call/expression |
| 1000 | `FUN_0052882c` | statement list |
| default | (inline) | `"Statement expected."` |

**Return values (signals)**: `0`=continue, `0xfffffffe` (−2)=exit/return done, `0xfffffffd` (−3)=break, `0xfffffffc` (−4)=continue, `0xffffffff` (−1)=error. Loop handlers (while `FUN_00528018`, do-until `FUN_00528108`, for `FUN_005281f8`, repeat `FUN_00527e24`) check for −3 (break) and −4 (continue) to control flow. If statement list returns any nonzero signal, control propagates up.

**Expression dispatch** `FUN_0052786c` (opcode→handler):
| Opcode | Handler | Semantics |
|--------|---------|-----------|
| 5 | (inline) | copy from `instr[4]` (constant) |
| 6 | `FUN_00526fc0` | function/script call |
| 7 | `FUN_00527530`+ref | variable reference (self) |
| 8 | `FUN_00527530`+ref | variable reference (other) |
| 0x3f2 | `FUN_0052777c` | unary operator |
| 0x3f3 | `FUN_005277c0` | binary operator |

**Unary operator table** `FUN_0052649c`: 0xcb → `!` (logical NOT), 0xd2 → `+` (identity, no-op), 0xd3 → `-` (negate), 0xdc → `~` (bitwise NOT).

**Binary operator table** `FUN_005265a4` (lines 26–267): 0x65→`==`, 0xc9→`&&`, 0xca→`||`, 0xcc→`<`, 0xcd→`<=`, 0xce→`!=`, 0xcf→`<>`, 0xd0→`>`, 0xd1→`>=`, 0xd2→`+`, 0xd3→`-`, 0xd4→`*`, 0xd5→`/`, 0xd6→div, 0xd7→mod, 0xd8→xor, 0xd9→`|`, 0xda→`&`, 0xdb→`^`, 0xdd→`<<`, 0xde→`>>`. Each entry: real-real → arithmetic/comparison, string-string → concatenation (for `+`) or error, returns result in output Value (type 0 = real, 1 = string). Comparison ops produce real (1.0 = true, 0.0 = false).

**Compound assignment** `FUN_00527920` (lines 52–132): 0x65→copy (assign), 0x66→`+=`, 0x67→`-=`, 0x68→`*=`, 0x69→`/=`, 0x72→`|=`, 0x73→`&=`, 0x74→`^=`. For compound ops, reads current value into temp, calls `FUN_005265a4` with corresponding arithmetic operator, writes back.

**If** `FUN_00527f28`: evaluates child[1] (condition), errors `"Boolean expression expected"` if type != 0 (real). If value < 0.0 → executes child[2] (else, if present). Else executes child[1] (then).

**Switch** `FUN_005286b4`: evaluates switch expression (child[1]), then iterates child instructions scanning for case (0x1b) / default (0x1c) opcodes. Case comparison: integer case values compared as reals; string case values compared via `strcmp`. Executes the matching case body. `FUN_004b18a4` skips ahead to next case/body (handles begin/end nesting). Default body runs if no case matches.

**With** `FUN_00528358`: evaluates instance expression (child[1]), iterates matching instances from the instance list (`PTR_DAT_0058fac4`, count at +0x68), executes body (child[2]) for each, with self set to the current instance and other preserved.

## §4 Builtin Function Table

**Registration**: `FUN_0052939c(name, handler, min_args, pro_flag)` — each entry is 0x50 (80) bytes: `name[0x00]` (64 B), `handler@0x44` (func ptr), `min_args@0x48` (int), `pro_flag@0x4c` (byte). Table base `DAT_0058f148`, count `DAT_0058f14c`. Resizes via `FUN_00406f20` (realloc) when capacity exceeded. 13 registration functions register **1,222** builtins (extracted call by call; the per-function line counts below sum to 1,252 because each function's own comment and definition lines match the same grep, and those 30 lines are the difference):

| Reg function | Count | Category |
|---|---|---|
| `FUN_0054eb34` | 135 | action_* |
| `FUN_00551ee0` | 63 | math/string |
| `FUN_0055d184` | 81 | move/sleep |
| `FUN_00562400` | 79 | file I/O |
| `FUN_00565dec` | 97 | splash/media |
| `FUN_00567624` | 29 | mplay |
| `FUN_0056b864` | 95 | event/date/time |
| `FUN_00570a4c` | 159 | resource lookup |
| `FUN_005736f4` | 82 | particles |
| `FUN_0057cfc0` | 110 | ds_* (data structures) |
| `FUN_0057f12c` | 42 | sound |
| `FUN_0058211c` | 74 | d3d (3D) |
| `FUN_0055760c` | 206 | display/draw/surface |

**Name lookup** `FUN_005294cc → FUN_00529064`: searches fast name array at `DAT_0058f140` (count `DAT_0058f144`, flags at `DAT_0058f13c`) for a matching name, falls through to `FUN_0051d940` (script lookup in `DAT_0058f10c`/count `DAT_0058f110`, CScript name at `[0x10]`). If found in script table, returns script ID with +100000 offset. Linear search then scans builtin table entries (name at `[0x00]`, stride 0x50) for name match.

**Call dispatch** `FUN_00526fc0(context, instruction, out_value)`:
1. Allocate local arg buffer `local_184[384]` (16 × 24 B) and `local_1ac[24]` (return value).
2. Evaluate each arg via `FUN_0052786c` on child instructions (`instr[0x2c]` array, `arg_count = instr[0x28]`). Results stored at `local_184 + i*0x18`.
3. Read `func_id = instr[0x04]`. If `func_id < 100000` → builtin; `100000 ≤ func_id < 500000` → script (`FUN_005290fc(func_id−100000, ...)`); `func_id ≥ 500000` → library (`FUN_0051da48(func_id−500000, ...)`).
4. **Builtin**: checks pro_flag — if `!global_pro_flag && builtin.pro_flag` → error `"This function is only available in the Pro Edition."`. Else calls `handler(self, other, arg_count, &return_value, 0xf, arg_buffer)`. Copies return value to output.
5. **Script** (`FUN_005290fc`): saves global arg buffer `PTR_DAT_0058f6e4` (384 B) to local, copies `arg_count` args from local buffer into global buffer, zeroes remaining slots, gets `CCode` from `CScript[0x08]` where `CScript = DAT_0058f13c[script_id]`, calls `FUN_00528cec(self, other, script_code, &return_value)` → `FUN_00528b3c`, restores global buffer.
6. **Library** (`FUN_0051da48`): similar pattern, ID offset by −500000.

**Handler signature**: `handler(self_instance, other_instance, arg_count, return_value*, call_type, arg_buffer*)`. `call_type=0xf` (15) for function calls; `call_type=6` for action calls (from `FUN_005299c0`).

**Global execution flags**: `PTR_DAT_0058f604` = execution-enabled flag (== −1 means running). `PTR_DAT_0058f71c` = global error flag (reset to 0 at start of `FUN_00528b3c`, nonzero on error). `PTR_DAT_0058f93c` = Pro Edition flag.

## §5 Variable Storage

**CVariableList** (vmt `0x004a8708`, 12 B): `[0x00]`=vmt, `[0x04]`=var_array_ptr, `[0x08]`=count. Variable entries are 40 B (0x28): `[0x00]`=var_id, `[0x04]`=?, `[0x08..0x17]`=Value (24 B), `[0x20]`=array_ptr (2D array, row-major with stride 0x28 per row). Array index encoding: `idx / 32000` = row, `idx % 32000` = column. `FUN_004a8a30` (read) / `FUN_004a88d4` (write).

**Global variable list** at `DAT_0058f124` (base of a CVariableList). `FUN_00525b34` (read) and `FUN_00525b24` (write) dispatch to `FUN_004a8a30`/`FUN_004a88d4` on this list.

**Instance variable list**: `CInstance[0x104]` holds the CVariableList pointer for that instance (size 368 B, vmt `0x004aa8c4`). `CInstance[0x108]` = deleted/invalid flag. `FUN_00525de8` (read) and `FUN_00525e20` (write): if var_id < 10000 → built-in via jump table `DAT_006c8e20` (80-byte entries: getter at `[0x00]`, active flag at `[0x04]`); if var_id ≥ 10000 → user var via `FUN_004a8a30`/`FUN_004a88d4` on `CInstance[0x104]`.

**Scope resolution** (`FUN_00525af8`): checks if var_id ≥ 100000 → returns flag from lookup array `DAT_006d2a6c`. Built-in scope IDs < 10000 (e.g., `x`, `y`, `speed`, `direction`, `hspeed`, `vspeed`, `gravity`, `health`, etc.).

**Scope types** (from `FUN_00527280`, the var-ref parser):
| Scope type | Meaning |
|---|---|
| −7 | existence check (returns 0 if not found) |
| −6 | self/other-dependent (global if ≥100000) |
| −5 | global (always) |
| −4 | noop (no value) |
| −3 | self or all/default |
| −2 | other instance |
| −1 | self instance |
| 0..10000 | built-in instance variable |
| ≥10000 | user-defined instance variable |

**Variable reference** (`FUN_00527280(context, instruction, &scope_type, &array_index, &value_ptr)`): called from `FUN_00527530` (opcode 7/8 var ref handler) and `FUN_00527920` (assignment handler). Determines scope, var name/id, array index (encoded as `row * 32000 + col`), and returns value pointer. Array index limits: errors `"Array index >= 32000"` and `"Negative array index"`. If no array subscript, `array_index = 0`.

**Default resolver** (`FUN_00525e74` read, `FUN_00526084` write): used by scope types −3 (default/all) — if var_id ≥ 100000 → global (`DAT_0058f124`); if < 10000 → built-in; else iterates instances via `PTR_DAT_0058fac4` (count at +0x68, capacity at +0x6c), calling instance var read/write on each matching instance. `FUN_004a8a30` has a flag at `PTR_DAT_0058faa0` — when set, returns default value (0) for missing variables instead of erroring.

## §6 Event Dispatch

**CEvent** (12 B): vmt@0x00 (`0x004b0498`), action_array@0x04 (CAction**), count@0x08. Constructor `FUN_004b04ec(event, with_data)`. Action accessor `FUN_004b04d8(event, index)` returns `event[0x04] + index*4` (CAction*), checks `event[0x08]` count.

**CAction** (340 B, 0x154): vmt@0x00 (`0x0052a0f0`), kind@0x08, sub_kind@0x0C, flag@0x10, flag@0x12 (char), type@0x14 (1=standard, 2=expression), func_id@0x18, CCode@0x20 (for type 2), arg_count@0x24, arg_refs@0x28 (int* array, −1=literal), target_instance@0x48 (−1=self, −2=other), pro_flag@0x4c, arg_values@0x70 (literal Values, 24 B each), expr_args@0x130 (CCode* array for arg expressions).

**Event execution pipeline**:
```
game loop → event handlers (FUN_004e523c Create, FUN_004e532c, FUN_004e5490, FUN_004e55b4, FUN_004e5668, FUN_004e571c, FUN_004e5794, FUN_004e5830, FUN_004e5b10, FUN_004e5db4)
  → FUN_004b20b0(instance, instance, event_type, 0)
    → reads CCode from CInstance[0xcc]
      → FUN_004b1ffc
        → FUN_004b1e34 (resolve code chain for event type)
          → per-action loop: FUN_004b1d8c(action)
            → kind 1 (begin block): FUN_004b1d30 (execute next actions until kind==2)
            → kind 5 (conditional repeat): FUN_004b1c0c (evaluate CAction[0x130] expression for count)
            → else: check CAction[0x11] flag → FUN_004b1910 or FUN_004b1a60 (standard action)
              → FUN_005299c0 or FUN_00529be4 (dispatch by func_id)
            → kind 2 (expression): FUN_004b1d8c dispatches to FUN_005295dc
              → runs CCode from CAction[0x20] via FUN_00528cbc → FUN_00528b3c
```

**`FUN_004b1d8c(action)`**: action kind dispatch:
- kind 1 → `FUN_004b1d30` (begin/end block — executes sub-actions in sequence until a kind==2 action is found, marking the end of the block)
- kind 5 → `FUN_004b1c0c` (conditional repeat — evaluates the CAction[0x130] expression as repeat count, executes the action body that many times)
- else → check `CAction[0x11]` flag: if set → `FUN_004b1910`, else → `FUN_004b1a60` (both lead to standard action execution)

**`FUN_004b1910`/`FUN_004b1a60`** (standard action executors):
- Set `PTR_DAT_0058fb50` = current action index (from the action list iteration).
- Call `FUN_005299c0(action, self_instance, other_instance, return_value)`.
- On error: call `FUN_0053f44c` (runtime error: `"ERROR in action N at time step M of time line T for object O"`).

**`FUN_005299c0`** (standard action dispatch): dispatches by func_id from `CAction[0x18]`:
- < 100000 → builtin handler call via table at `PTR_DAT_0058fbe8` (= `DAT_0058f148`), same signature as `FUN_00526fc0` but with `call_type=6` (action context).
- 100000–500000 → script (`FUN_005290fc`).
- ≥ 500000 → library (`FUN_0051da48`).

**`FUN_005295dc`** (expression action): type 2 action — executes the `CCode` stored at `CAction[0x20]` via `FUN_00528cbc(context) → FUN_00528b3c`.

**Script call wrapper** `FUN_00528cbc`: saves `PTR_DAT_0058f71c` (error flag) and `PTR_DAT_0058fb98`/`PTR_DAT_0058f589` (call stack state), calls `FUN_00528b3c`, on failure calls `FUN_0053f44c`. Script call wrapper `FUN_00528cec`: calls `FUN_00528b3c`, on failure sets return value to `"ERROR"`.

**Event type names** (`FUN_0051c160 @0x0051c160`): 0=Create, 1=Destroy, 2=Alarm, 3=Step, 4=Collision, 5=Keyboard, 6=Mouse, 7=Other, 8=Draw, 9=Key Press, 10=Key Release, 11=Trigger.

**Error strings** (`out/strings.csv`): `"ERROR in"` @0x53f624, `"action number "` @0x53f650, `"at time step "` @0x53f680, `"of time line "` @0x53f6b0, `"for object "` @0x53f768. Compile-time errors from `FUN_0053ee54` (build `"Error in code at line X at position Y"` using `FUN_00543cb0` for format).
