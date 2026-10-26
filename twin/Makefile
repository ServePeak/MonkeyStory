# The C twin: transcribed from the decompilation, byte-exact by contract.
CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra -Iinclude
LIBSRC := $(filter-out src/main.c src/test_%.c,$(wildcard src/*.c))
LIBOBJ := $(LIBSRC:.c=.o)
TESTS_WITH_MAIN := $(shell grep -l "^int main" src/test_*.c 2>/dev/null)
TESTS := $(patsubst src/%.c,%,$(TESTS_WITH_MAIN))

all: twin_test $(TESTS)

twin_test: src/main.o $(LIBOBJ)
	$(CC) $(CFLAGS) -o $@ src/main.o $(LIBOBJ) -lz

test_%: src/test_%.o $(LIBOBJ)
	$(CC) $(CFLAGS) -o $@ $< $(LIBOBJ) -lz

clean:
	rm -f twin_test test_* src/*.o
