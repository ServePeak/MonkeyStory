# The C twin: transcribed from the decompilation, byte-exact by contract.
CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra -Iinclude
SRC := $(wildcard src/*.c)
OBJ := $(SRC:.c=.o)

all: twin_test

twin_test: $(OBJ)
	$(CC) $(CFLAGS) -o $@ $(OBJ) -lz

src/%.o: src/%.c
	$(CC) $(CFLAGS) -c $< -o $@

clean:
	rm -f twin_test src/*.o

test: twin_test
	./twin_test
