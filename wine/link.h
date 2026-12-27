/* The host's link to Auri (link.c). */
#ifndef AURI_WINE_LINK_H
#define AURI_WINE_LINK_H

#include <winsock2.h>
#include <windows.h>

/* Ready to link; `info` names Auri's file, or NULL for where Auri keeps it. */
void link_start(const wchar_t *info);
/* Open the link when it is not: true when it is open. */
int link_connect(void);
/* Whether the link is open, without a word to Auri. */
int link_is_up(void);
/* Ask Auri whether it is there: false (and the link closed) when not. */
int link_check(void);
/* Send a frame; with `answer`, wait for Auri's frame of the same kind back. False when the link failed. */
int link_send(char kind, const char *payload, unsigned length, char *answer, unsigned room, unsigned *answered);
/* `link_send` of `prefix` and then `text` in UTF-8 (cut to fit in a frame). */
int link_send_text(char kind, const wchar_t *text, const char *prefix, unsigned prefix_length, char *answer, unsigned room, unsigned *answered);
/* A connection of its own, greeted, on which Auri has `wait_ms` to answer: INVALID_SOCKET when there is none. */
SOCKET link_open(DWORD wait_ms);
/* `link_send` and `link_send_text` on a connection of its own. */
int link_exchange(SOCKET s, char kind, const char *payload, unsigned length, char *answer, unsigned room, unsigned *answered);
int link_exchange_text(SOCKET s, char kind, const wchar_t *text, const char *prefix, unsigned prefix_length, char *answer, unsigned room, unsigned *answered);
/* One frame on a connection of its own, written or read (at most `room` bytes kept). */
int link_write(SOCKET s, char kind, const char *payload, unsigned length);
/* `link_write` of `prefix` and then `text` in UTF-8 (cut to fit in a frame). */
int link_write_text(SOCKET s, char kind, const wchar_t *text, const char *prefix, unsigned prefix_length);
int link_read(SOCKET s, char *kind, char *payload, unsigned room, unsigned *length);

/* The prefix this host serves, as a path of the system Wine runs on, in UTF-8: its length, 0 when it cannot be told. */
unsigned link_prefix(char *out, unsigned room);

#endif
