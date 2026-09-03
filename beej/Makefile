CC = cc
CFLAGS = -Wall -Wextra -g

PROGS = showip

all: $(PROGS)

clean:
	rm -f $(PROGS)
	rm -rf *.dSYM

# Build with real GNU gcc on Linux, matching the environment the guide assumes.
linux:
	docker run --rm -v "$$PWD":/src -w /src gcc:14 sh -c "make clean && make CC=gcc"

.PHONY: all clean linux
