CC ?= gcc
CFLAGS ?= -Os
CFLAGS += -std=gnu11 -Wall -Wextra -Wno-unused-parameter -ffunction-sections -fdata-sections
LDFLAGS += -Wl,--gc-sections
LDLIBS += -lubus -lubox

SRCS := main.c ubus.c xpp.c status.c handlers.c settings.c sha1.c
OBJS := $(SRCS:.c=.o)

xboxd: $(OBJS)
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)

%.o: %.c xboxd.h
	$(CC) $(CFLAGS) -c -o $@ $<

clean:
	rm -f xboxd $(OBJS)

.PHONY: clean
