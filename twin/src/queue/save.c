/* save.c — game_save / game_load: the runner's MSAV state file.
 *
 * Sources:
 *   writer  FUN_004e5b10 (decompile/out/decompiled/004e5b10_FUN_004e5b10.c)
 *   reader  FUN_004e58c5 (decompile/out/decompiled/004e58c5_FUN_004e58c5.c)
 *   layout  decompile/notes/subsystem-io.md §"Saves"
 *   Rust ref crates/gmrt/src/save.rs
 *
 * Field order and types (each written through the runner's stream
 * primitives — dword FUN_004813d0, double FUN_004813e4, bool
 * FUN_004814a8 — so a dword stays 4 bytes and health is an 8-byte
 * IEEE-754 double, per subsystem-data-formats.md):
 *
 *   0x004e5ba7  dword  0x21c                              (version)
 *   0x004e5bb7  dword  *PTR_DAT_0058f764                  (game id)
 *   0x004e5bc7  dword  *PTR_DAT_0058f408                  (room index)
 *   0x004e5bd7  dword  *PTR_DAT_0058f43c                  (transition kind)
 *   0x004e5be7  dword  *PTR_DAT_0058f800                  (score, as dword)
 *   0x004e5bf7  dword  *PTR_DAT_0058f56c                  (lives, as dword)
 *   0x004e5c09  dbl    *PTR_DAT_0058f5fc                  (health, 8 bytes)
 *   0x004e5c19  dword  *PTR_DAT_0058f838                  (uninterpreted)
 *   0x004e5c29  dword  *PTR_DAT_0058f468                  (frame counter, dword)
 *   0x004e5c3a  bool   *PTR_DAT_0058f984                  (draw flag, 4 bytes)
 *   0x004e5c42  --     FUN_00525b44                       (globals block)
 *   0x004e5c53  dword  room count of *PTR_DAT_0058f5f8
 *   0x004e5c75  per room: bool (slot occupied) then FUN_004aea0c
 *   0x004e5c9a  dword  *PTR_DAT_0058f948
 *   0x004e5caa  dword  *PTR_DAT_0058f4b8
 *
 * The reader FUN_004e58c5's decompile carries no per-call stack anchors;
 * its step cites below are sequence-order annotations against the
 * decompile's statement order, and it rejects a version mismatch
 * ("Cannot load game saved with other version.", line 71 of the
 * decompile) or an id mismatch ("This is a save file for a different
 * game!", line 66).
 *
 * Out-of-batch callees are externs with cited signatures; the owning
 * waves complete them. No Ghidra pseudotypes.
 */
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>

/* --- stream primitives (subsystem-data-formats.md §Primitive readers) --- */
extern void     FUN_004813d0(void *stream, uint32_t v);   /* 0x004813d0: write dword  */
extern void     FUN_004813e4(void *stream, double v);     /* 0x004813e4: write 8-byte IEEE-754 double */
extern void     FUN_004814a8(void *stream, uint8_t b);    /* 0x004814a8: write bool (dword, v & 0x7f) */
extern uint32_t FUN_004812f0(void *stream);               /* 0x004812f0: read u32     */
extern double   FUN_00481304(void *stream);               /* 0x00481304: read 8-byte double (ST0) */
extern uint8_t  FUN_004813b8(void *stream);               /* 0x004813b8: read u32, truthy = bool   */

/* --- stream lifecycle --- */
extern void *FUN_00404a00(void *vmt, int32_t flag);        /* 0x00404a00: construct the CStream (PTR_vmt_CStream_0048127c) */
extern void  FUN_00404a30(void *stream);                   /* 0x00404a30: destroy the stream */
extern void  FUN_0041e45c(void *stream, void *filename);   /* 0x0041e45c: flush the stream to the named file */
extern void  FUN_004e5d00(void *stream, void *filename);   /* 0x004e5d00: writer's cleanup (free stream + string) */

/* --- strings / messages --- */
extern void  FUN_00405de8(void *str);                      /* 0x00405de8: string fcall deref */
extern int32_t FUN_00405f3c(const char *lit, void *str);   /* 0x00405f3c: literal compare */
extern void  FUN_00405c44(void *dst, const char *a, void *b); /* 0x00405c44: concat */
extern void  FUN_0053f44c(const char *msg, int32_t kind);  /* 0x0053f44c: show message */

/* --- engine-state accessors (owned by the globals/loader waves) --- */
extern int32_t FUN_00406d64(void *list);                   /* 0x00406d64: list length */
extern void   FUN_00406f20(void *list, void *filler, int32_t one, int32_t count); /* 0x00406f20: set count, filling */
extern void   FUN_00525b44(void *stream);                  /* 0x00525b44: write the globals block */
extern void   FUN_00525ba4(void *stream);                  /* 0x00525ba4: read the globals block */
extern void   FUN_004aea0c(void *room, void *stream);      /* 0x004aea0c: write one room's state */
extern void  *FUN_004ada00(void *vmt, int32_t flag);       /* 0x004ada00: construct a room (CBack/CView vmt site) */
extern void   FUN_004ae4dc(void *room);                    /* 0x004ae4dc: init the room from the loaded defs */
extern void   FUN_004bf774(void);                          /* 0x004bf774: post-load restart hook */
extern void   FUN_00405934(void *str);                     /* 0x00405934: string cleanup */

/* --- the runner's engine-state globals (each cites its data address) --- */
extern void   *PTR_DAT_0058f764;  /* -> the game's registration id dword   */
extern void   *PTR_DAT_0058f408;  /* -> the room index dword               */
extern void   *PTR_DAT_0058f43c;  /* -> the transition kind dword          */
extern void   *PTR_DAT_0058f800;  /* -> the score dword                    */
extern void   *PTR_DAT_0058f56c;  /* -> the lives dword                    */
extern void   *PTR_DAT_0058f5fc;  /* -> the health double                  */
extern void   *PTR_DAT_0058f838;  /* -> an uninterpreted dword             */
extern void   *PTR_DAT_0058f468;  /* -> the frame counter dword            */
extern void   *PTR_DAT_0058f984;  /* -> the draw-flag byte                 */
extern void   *PTR_DAT_0058f948;  /* -> trailing dword 1                   */
extern void   *PTR_DAT_0058f4b8;  /* -> trailing dword 2                   */
extern void   *PTR_DAT_0058f5f8;  /* -> the loaded-rooms list pointer      */
extern void   *PTR_DAT_0058fac4;  /* -> the current-room pointer slot      */
extern void   *PTR_DAT_0058f8a4;  /* -> the secure-mode byte               */
extern void   *PTR_vmt_CStream_0048127c; /* the TStream vmt                */
extern void   *PTR_DAT_004af9d8;  /* the list-fill default (0)             */
extern void   *PTR_orphan_004ad544_004ad4f8; /* the room vmt site          */
extern char    DAT_004e5d44[];    /* secure-mode allowed-prefix 1          */
extern char    DAT_004e5d50[];    /* secure-mode allowed-prefix 2          */

/* The reader FUN_004e58c5 reads through the same implicit stream the
 * caller opened; the twin makes the handle explicit (the decompile
 * drops the register-passed self on 0x004812f0/0x00481304/0x004813b8). */

/* game_save — FUN_004e5b10 @ 0x004e5b10 (body 0x004e5b10-0x004e5ccc). */
void FUN_004e5b10(void *filename)
{
    void  *stream;
    void **rooms;
    void  *msg;
    int32_t n;
    int32_t i;

    FUN_00405de8(filename);                                   /* 0x004e5b2c */

    if (*(uint8_t *)PTR_DAT_0058f8a4 != 0) {                  /* 0x004e5b44: secure mode */
        if (FUN_00405f3c(DAT_004e5d44, filename) == 0 &&      /* 0x004e5b57 */
            FUN_00405f3c(DAT_004e5d50, filename) == 0) {      /* 0x004e5b68 */
            FUN_00405c44(&msg,                                /* 0x004e5b7c */
                         "In secure mode you cannot save game to file ",
                         filename);
            FUN_0053f44c(msg, 0);                             /* 0x004e5b86 */
            FUN_00405934(&msg);
            FUN_00405934(&filename);
            return;                                           /* 0x004e5d2a */
        }
    }

    stream = FUN_00404a00(PTR_vmt_CStream_0048127c, 1);       /* 0x004e5b97 */

    FUN_004813d0(stream, 0x21c);                              /* 0x004e5ba7: version */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f764);      /* 0x004e5bb7: game id */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f408);      /* 0x004e5bc7: room index */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f43c);      /* 0x004e5bd7: transition kind */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f800);      /* 0x004e5be7: score (dword) */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f56c);      /* 0x004e5bf7: lives (dword) */
    FUN_004813e4(stream, *(double *)PTR_DAT_0058f5fc);        /* 0x004e5c09: health (double) */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f838);      /* 0x004e5c19: uninterpreted */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f468);      /* 0x004e5c29: frame counter (dword) */
    FUN_004814a8(stream, *(uint8_t *)PTR_DAT_0058f984);       /* 0x004e5c3a: draw flag */
    FUN_00525b44(stream);                                     /* 0x004e5c42: globals block */

    rooms = *(void ***)PTR_DAT_0058f5f8;
    n = FUN_00406d64(rooms);                                  /* 0x004e5c53 */
    fprintf(stderr, "save: rooms=%p n=%d\n", rooms, n);
    FUN_004813d0(stream, (uint32_t)n);
    if (n - 1 >= 0) {                                         /* 0x004e5c5a */
        i = 0;
        do {
            FUN_004814a8(stream, rooms[i] != 0);              /* 0x004e5c75 */
            if (rooms[i] != 0) {
                FUN_004aea0c(rooms[i], stream);               /* 0x004e5c86 */
            }
            i++;
            n--;
        } while (n != 0);
    }

    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f948);      /* 0x004e5c9a */
    FUN_004813d0(stream, *(uint32_t *)PTR_DAT_0058f4b8);      /* 0x004e5caa */

    FUN_0041e45c(stream, filename);                           /* 0x004e5cba: flush to file (thunk_FUN_00404f10 block) */
    FUN_004e5d00(stream, filename);                           /* 0x004e5d22: cleanup (0x4e5d2a) */
}

/* game_load — FUN_004e58c5 @ 0x004e58c5 (body 0x004e58c5-0x004e5a6f). */
void FUN_004e58c5(void *stream)
{
    int32_t  n;
    int32_t  i;
    void   **rooms;

    n = (int32_t)FUN_004812f0(stream);                        /* 0x004e58ca */
    if (n != 0x21c) {
        FUN_0053f44c("Cannot load game saved with other version.", 0); /* 0x004e5a51 */
        FUN_00404a30(stream);
        return;
    }

    n = (int32_t)FUN_004812f0(stream);                        /* 0x004e58e2 */
    if (n != *(int32_t *)PTR_DAT_0058f764) {
        FUN_0053f44c("This is a save file for a different game!", 0); /* 0x004e5a3d */
        FUN_00404a30(stream);
        return;
    }

    *(uint32_t *)PTR_DAT_0058f408 = FUN_004812f0(stream);     /* 0x004e58f3: room index */
    *(uint32_t *)PTR_DAT_0058f43c = FUN_004812f0(stream);     /* 0x004e58ff: transition kind */
    *(uint32_t *)PTR_DAT_0058f800 = FUN_004812f0(stream);     /* 0x004e590b: score (dword) */
    *(uint32_t *)PTR_DAT_0058f56c = FUN_004812f0(stream);     /* 0x004e5917: lives (dword) */
    *(double *)PTR_DAT_0058f5fc   = FUN_00481304(stream);     /* 0x004e5923: health (double) */
    *(uint32_t *)PTR_DAT_0058f838 = FUN_004812f0(stream);     /* 0x004e5932: uninterpreted */
    *(uint32_t *)PTR_DAT_0058f468 = FUN_004812f0(stream);     /* 0x004e593e: frame counter (dword) */
    *(uint8_t *)PTR_DAT_0058f984  = FUN_004813b8(stream);     /* 0x004e594a: draw flag */
    FUN_00525ba4(stream);                                     /* 0x004e5955: globals block */

    rooms = *(void ***)PTR_DAT_0058f5f8;
    n = (int32_t)FUN_004812f0(stream);                        /* 0x004e5961: room count */
    FUN_00406f20(rooms, PTR_DAT_004af9d8, 1, n);              /* 0x004e596b: resize, fill with 0 */
    if (n - 1 >= 0) {
        i = 0;
        do {
            FUN_00404a30(rooms[i]);                           /* 0x004e5986: free the old room */
            rooms[i] = 0;
            if (FUN_004813b8(stream) != 0) {                  /* 0x004e5997: slot occupied */
                rooms[i] = FUN_004ada00(PTR_orphan_004ad544_004ad4f8, 1); /* 0x004e59a6 */
                FUN_004ae4dc(rooms[i]);                       /* 0x004e59b3: init from defs */
            }
            i++;
            n--;
        } while (n != 0);
    }

    *(void **)PTR_DAT_0058fac4 = rooms[*(int32_t *)PTR_DAT_0058f408]; /* 0x004e59cf: current room */
    *(uint32_t *)PTR_DAT_0058f948 = FUN_004812f0(stream);     /* 0x004e59dd: trailing dword 1 */
    *(uint32_t *)PTR_DAT_0058f4b8 = FUN_004812f0(stream);     /* 0x004e59e9: trailing dword 2 */

    FUN_00404a30(stream);                                     /* 0x004e59f5: free the stream */
    FUN_004bf774();                                           /* 0x004e59fd: post-load hook */
}
