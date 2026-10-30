# The C twin: transcribed from the decompilation, byte-exact by contract.
CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra -Iinclude
LIBSRC := $(filter-out src/main.c src/test_%.c src/dump_render.c src/dump_sprite.c,$(wildcard src/*.c src/queue/*.c))
LIBOBJ := $(LIBSRC:.c=.o)
TESTS_WITH_MAIN := $(shell grep -l "^int main" src/test_*.c 2>/dev/null)
TESTS := $(filter-out %_main,$(patsubst src/%.c,%,$(TESTS_WITH_MAIN)))
# test_vm.c exposes functions, not a main; its driver lives in
# test_vm_main.c. Link any src/test_*_main.c into its matching test.
TEST_MAINS := src/test_vm_main.c

all: twin_test $(TESTS)

twin_test: src/main.o $(LIBOBJ)
	$(CC) $(CFLAGS) -o $@ src/main.o $(LIBOBJ) -lz

test_%: src/test_%.o $(LIBOBJ)
	$(CC) $(CFLAGS) -o $@ $< $(LIBOBJ) -lz

test_vm: src/test_vm.o src/test_vm_main.o $(LIBOBJ)
	$(CC) $(CFLAGS) -o $@ src/test_vm.o src/test_vm_main.o $(LIBOBJ) -lz

twin_render_boot: src/dump_render.o $(LIBOBJ)
	$(CC) $(CFLAGS) -o $@ src/dump_render.o $(LIBOBJ) -lz

clean:
	rm -f twin_test test_* src/*.o
