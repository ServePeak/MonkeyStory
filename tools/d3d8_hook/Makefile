# tools/d3d8_hook — Wine D3D8 Present-capture hook (oracle M0/B1)
#
# Targets i686-w64-mingw32 (the game is PE32). Both toolchains are built;
# the 32-bit one is what the game needs.

CC      ?= i686-w64-mingw32-gcc
CFLAGS  ?= -O2 -Wall -Wno-format-truncation
LDFLAGS  = -Wl,--kill-at

all: d3d8_hook.dll d3d8_probe.exe

d3d8_hook.dll: d3d8_hook.c
	$(CC) -shared -O2 -Wall -Wno-format-truncation -o $@ d3d8_hook.c $(LDFLAGS)

d3d8_probe.exe: d3d8_probe.c
	$(CC) -O2 -Wall -o $@ d3d8_probe.c -ld3d8

# Compile-time check that the vtable slots in d3d8_hook.c match the header
# layout (Present = device slot 15, CreateDevice = d3d8 slot 15).
check: vtable_check.c
	$(CC) -c -o vtable_check.o vtable_check.c && echo "vtable slots OK"

clean:
	rm -f d3d8_hook.dll d3d8_probe.exe vtable_check.o

.PHONY: all clean
