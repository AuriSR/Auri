/*
 * The host's link to Auri: a TCP connection on the loopback to the port
 * Auri names in its file (`$XDG_RUNTIME_DIR/auri/wine/wine.json`, readable by
 * the user alone), with the secret that file holds. Wine has no Unix
 * sockets for Windows programs, and any user of the computer could reach a
 * port, or listen on it once Auri has stopped: each end proves to the other
 * that it knows the secret, which neither sends (crates/auri/src/wine.rs
 * says how), Auri first.
 *
 * Every message is a frame: a kind (one byte), the length of what follows
 * (four bytes, least significant first), and that many bytes of UTF-8.
 */
#include "link.h"

#include <bcrypt.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <ws2tcpip.h>

#define MAX_FRAME (64 * 1024)
/* A nonce: 32 random bytes in hexadecimal; a proof is as long. */
#define NONCE 64
/* How long Auri has to answer, on the link every call shares. */
#define LINK_WAIT_MS 5000

static SOCKET g_socket = INVALID_SOCKET;
static CRITICAL_SECTION g_lock;
static volatile LONG g_up = 0;
static wchar_t g_info[1024];

static int send_all(SOCKET s, const char *data, int length) {
	while (length > 0) {
		int sent = send(s, data, length, 0);
		if (sent <= 0) {
			return 0;
		}
		data += sent;
		length -= sent;
	}
	return 1;
}

static int receive_all(SOCKET s, char *data, int length) {
	while (length > 0) {
		int got = recv(s, data, length, 0);
		if (got <= 0) {
			return 0;
		}
		data += got;
		length -= got;
	}
	return 1;
}

static int send_frame(SOCKET s, char kind, const char *payload, unsigned length) {
	unsigned char head[5] = {(unsigned char)kind, length & 0xFF, (length >> 8) & 0xFF, (length >> 16) & 0xFF, (length >> 24) & 0xFF};
	return send_all(s, (const char *)head, 5) && (length == 0 || send_all(s, payload, (int)length));
}

/* A frame's kind and payload (at most `room` bytes kept, the rest read and dropped). */
static int receive_frame(SOCKET s, char *kind, char *payload, unsigned room, unsigned *length) {
	unsigned char head[5];
	if (!receive_all(s, (char *)head, 5)) {
		return 0;
	}
	unsigned size = head[1] | (head[2] << 8) | (head[3] << 16) | ((unsigned)head[4] << 24);
	if (size > MAX_FRAME) {
		return 0;
	}
	char *body = malloc(size + 1);
	if (!body || (size && !receive_all(s, body, (int)size))) {
		free(body);
		return 0;
	}
	*kind = (char)head[0];
	*length = size < room ? size : room;
	memcpy(payload, body, *length);
	free(body);
	return 1;
}

static void hexadecimal(const unsigned char *bytes, size_t count, char *out) {
	static const char digits[] = "0123456789abcdef";
	for (size_t i = 0; i < count; i++) {
		out[2 * i] = digits[bytes[i] >> 4];
		out[2 * i + 1] = digits[bytes[i] & 15];
	}
	out[2 * count] = 0;
}

/* A nonce of the system's random source. */
static int nonce(char out[NONCE + 1]) {
	unsigned char bytes[NONCE / 2];
	if (!BCRYPT_SUCCESS(BCryptGenRandom(NULL, bytes, sizeof(bytes), BCRYPT_USE_SYSTEM_PREFERRED_RNG))) {
		return 0;
	}
	hexadecimal(bytes, sizeof(bytes), out);
	return 1;
}

/* What proves that `who` knows `token`, for the other end's `other` nonce: SHA-256 of the three, in hexadecimal. */
static int proof(const char *who, const char *token, const char *other, size_t other_length, char out[NONCE + 1]) {
	BCRYPT_ALG_HANDLE algorithm;
	BCRYPT_HASH_HANDLE hash;
	unsigned char digest[32];
	int ok = 0;
	if (!BCRYPT_SUCCESS(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_SHA256_ALGORITHM, NULL, 0))) {
		return 0;
	}
	if (BCRYPT_SUCCESS(BCryptCreateHash(algorithm, &hash, NULL, 0, NULL, 0, 0))) {
		ok = BCRYPT_SUCCESS(BCryptHashData(hash, (PUCHAR)who, (ULONG)strlen(who), 0)) &&
		     BCRYPT_SUCCESS(BCryptHashData(hash, (PUCHAR)token, (ULONG)strlen(token), 0)) &&
		     BCRYPT_SUCCESS(BCryptHashData(hash, (PUCHAR)other, (ULONG)other_length, 0)) &&
		     BCRYPT_SUCCESS(BCryptFinishHash(hash, digest, sizeof(digest), 0));
		BCryptDestroyHash(hash);
	}
	BCryptCloseAlgorithmProvider(algorithm, 0);
	if (ok) {
		hexadecimal(digest, sizeof(digest), out);
	}
	SecureZeroMemory(digest, sizeof(digest));
	return ok;
}

/* Equal, in a time that does not tell how much of it was. */
static int same(const char *a, const char *b, size_t length) {
	unsigned char differ = 0;
	for (size_t i = 0; i < length; i++) {
		differ |= (unsigned char)(a[i] ^ b[i]);
	}
	return differ == 0;
}

/* The greeting: Auri proves it knows the secret, then the host does. */
static int greet(SOCKET s, const char *token) {
	char ours[NONCE + 1], expected[NONCE + 1], mine[NONCE + 1], hello[32 + NONCE], answer[2 * NONCE + 1], kind = 0;
	unsigned length = 0;
	if (!nonce(ours)) {
		return 0;
	}
	int n = snprintf(hello, sizeof(hello), "auri-wine 2 %s", ours);
	int ok = send_frame(s, 'H', hello, (unsigned)n) && receive_frame(s, &kind, answer, sizeof(answer) - 1, &length) && kind == 'O' &&
	         length == 2 * NONCE && proof("auri", token, ours, NONCE, expected) && same(answer + NONCE, expected, NONCE) &&
	         proof("host", token, answer, NONCE, mine) && send_frame(s, 'A', mine, NONCE) && receive_frame(s, &kind, answer, sizeof(answer) - 1, &length) &&
	         kind == 'A';
	SecureZeroMemory(expected, sizeof(expected));
	SecureZeroMemory(mine, sizeof(mine));
	return ok;
}

/* A Unix path, as Wine opens one from a Windows program. */
static void unix_path(wchar_t *path, size_t room, const wchar_t *unix) {
	_snwprintf(path, room, L"\\\\?\\unix%ls", unix);
	path[room - 1] = 0;
	for (wchar_t *c = path + 8; *c; c++) {
		if (*c == L'/') {
			*c = L'\\';
		}
	}
}

/* The file Auri names its port and secret in, the `which`th place to look:
 * the one given, `AURI_WINE_INFO`, Auri's own in the runtime directory, the
 * copy `auri wine setup` keeps in the prefix. False when there is none. */
static int info_path(int which, wchar_t *path, size_t room) {
	wchar_t value[900];
	DWORD n;
	path[0] = 0;
	switch (which) {
	case 0:
		wcsncpy(path, g_info, room - 1);
		path[room - 1] = 0;
		return 1;
	case 1:
		n = GetEnvironmentVariableW(L"AURI_WINE_INFO", value, ARRAYSIZE(value));
		if (n > 0 && n < ARRAYSIZE(value)) {
			unix_path(path, room, value);
		}
		return 1;
	case 2:
		n = GetEnvironmentVariableW(L"XDG_RUNTIME_DIR", value, ARRAYSIZE(value) - 24);
		if (n > 0 && n < ARRAYSIZE(value) - 24) {
			wcscat(value, L"/auri/wine/wine.json");
			unix_path(path, room, value);
		}
		return 1;
	case 3:
		n = GetEnvironmentVariableW(L"ProgramData", value, ARRAYSIZE(value) - 20);
		if (n > 0 && n < ARRAYSIZE(value) - 20) {
			_snwprintf(path, room, L"%ls\\Auri\\wine.json", value);
			path[room - 1] = 0;
		}
		return 1;
	default:
		return 0;
	}
}

/* The port and the secret, from `{"port": 1234, "token": "…"}`. */
static int read_info(unsigned short *port, char *token, size_t room) {
	wchar_t path[1024];
	HANDLE f = INVALID_HANDLE_VALUE;
	for (int which = 0; f == INVALID_HANDLE_VALUE && info_path(which, path, ARRAYSIZE(path)); which++) {
		if (path[0]) {
			f = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, 0, NULL);
		}
	}
	if (f == INVALID_HANDLE_VALUE) {
		return 0;
	}
	char text[1024] = {0};
	DWORD got = 0;
	ReadFile(f, text, sizeof(text) - 1, &got, NULL);
	CloseHandle(f);
	const char *p = strstr(text, "\"port\"");
	const char *t = strstr(text, "\"token\"");
	if (!p || !t) {
		return 0;
	}
	p = strchr(p + 6, ':');
	t = strchr(t + 7, '"');
	if (!p || !t) {
		return 0;
	}
	long number = strtol(p + 1, NULL, 10);
	const char *end = strchr(t + 1, '"');
	if (number <= 0 || number > 65535 || !end || (size_t)(end - t - 1) >= room) {
		return 0;
	}
	*port = (unsigned short)number;
	memcpy(token, t + 1, end - t - 1);
	token[end - t - 1] = 0;
	return 1;
}

/* A connection to Auri, greeted, on which Auri has `wait_ms` to answer anything. */
SOCKET link_open(DWORD wait_ms) {
	unsigned short port;
	char token[128];
	if (!read_info(&port, token, sizeof(token))) {
		return INVALID_SOCKET;
	}
	SOCKET s = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
	if (s == INVALID_SOCKET) {
		SecureZeroMemory(token, sizeof(token));
		return s;
	}
	struct sockaddr_in to = {0};
	to.sin_family = AF_INET;
	to.sin_port = htons(port);
	to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
	/* Whatever listens there may never answer: no call waits on it for ever. */
	setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (const char *)&wait_ms, sizeof(wait_ms));
	setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, (const char *)&wait_ms, sizeof(wait_ms));
	int ok = connect(s, (struct sockaddr *)&to, sizeof(to)) == 0 && greet(s, token);
	SecureZeroMemory(token, sizeof(token));
	if (!ok) {
		closesocket(s);
		return INVALID_SOCKET;
	}
	return s;
}

static SOCKET open_link(void) {
	return link_open(LINK_WAIT_MS);
}

void link_start(const wchar_t *info) {
	WSADATA w;
	WSAStartup(MAKEWORD(2, 2), &w);
	InitializeCriticalSection(&g_lock);
	if (info) {
		wcsncpy(g_info, info, ARRAYSIZE(g_info) - 1);
	}
}

int link_is_up(void) {
	return InterlockedCompareExchange(&g_up, 0, 0) != 0;
}

int link_connect(void) {
	EnterCriticalSection(&g_lock);
	if (g_socket == INVALID_SOCKET) {
		g_socket = open_link();
		InterlockedExchange(&g_up, g_socket != INVALID_SOCKET);
	}
	int up = g_socket != INVALID_SOCKET;
	LeaveCriticalSection(&g_lock);
	return up;
}

static void drop(void) {
	if (g_socket != INVALID_SOCKET) {
		closesocket(g_socket);
		g_socket = INVALID_SOCKET;
	}
	InterlockedExchange(&g_up, 0);
}

int link_check(void) {
	EnterCriticalSection(&g_lock);
	int up = g_socket != INVALID_SOCKET;
	if (up) {
		char kind = 0, answer[8];
		unsigned length = 0;
		up = send_frame(g_socket, 'P', NULL, 0) && receive_frame(g_socket, &kind, answer, sizeof(answer), &length) && kind == 'P';
		if (!up) {
			drop();
		}
	}
	LeaveCriticalSection(&g_lock);
	return up;
}

int link_exchange(SOCKET s, char kind, const char *payload, unsigned length, char *answer, unsigned room, unsigned *answered) {
	char got = 0;
	return send_frame(s, kind, payload, length) && (!answer || (receive_frame(s, &got, answer, room, answered) && got == kind));
}

int link_send(char kind, const char *payload, unsigned length, char *answer, unsigned room, unsigned *answered) {
	EnterCriticalSection(&g_lock);
	/* Auri started since the last try: what is asked now is not lost. */
	if (g_socket == INVALID_SOCKET) {
		g_socket = open_link();
		InterlockedExchange(&g_up, g_socket != INVALID_SOCKET);
	}
	int ok = g_socket != INVALID_SOCKET && send_frame(g_socket, kind, payload, length);
	if (ok && answer) {
		char got = 0;
		ok = receive_frame(g_socket, &got, answer, room, answered) && got == kind;
	}
	if (!ok) {
		drop();
	}
	LeaveCriticalSection(&g_lock);
	return ok;
}

/* `prefix` and then `text` in UTF-8, cut at a character to fit in a frame: NULL when it cannot be made. */
static char *text_frame(const wchar_t *text, const char *prefix, unsigned prefix_length, unsigned *length) {
	if (!text) {
		text = L"";
	}
	/* Each character is a byte of UTF-8 at least: more than a frame holds is not looked at. */
	size_t count = wcsnlen(text, MAX_FRAME);
	if (count > 0 && count == MAX_FRAME && IS_HIGH_SURROGATE(text[count - 1])) {
		count--;
	}
	int needed = count ? WideCharToMultiByte(CP_UTF8, 0, text, (int)count, NULL, 0, NULL, NULL) : 0;
	char *utf8 = malloc(prefix_length + (size_t)needed + 1);
	if (!utf8 || (count && needed <= 0)) {
		free(utf8);
		return NULL;
	}
	memcpy(utf8, prefix, prefix_length);
	if (count) {
		WideCharToMultiByte(CP_UTF8, 0, text, (int)count, utf8 + prefix_length, needed, NULL, NULL);
	}
	unsigned room = MAX_FRAME - prefix_length, kept = (unsigned)needed;
	if (kept > room) {
		/* Not in the middle of a character: its following bytes are 10xxxxxx. */
		for (kept = room; kept > 0 && ((unsigned char)utf8[prefix_length + kept] & 0xC0) == 0x80; kept--) {
		}
	}
	*length = prefix_length + kept;
	return utf8;
}

int link_send_text(char kind, const wchar_t *text, const char *prefix, unsigned prefix_length, char *answer, unsigned room, unsigned *answered) {
	unsigned length = 0;
	char *frame = text_frame(text, prefix, prefix_length, &length);
	int ok = frame && link_send(kind, frame, length, answer, room, answered);
	free(frame);
	return ok;
}

int link_exchange_text(SOCKET s, char kind, const wchar_t *text, const char *prefix, unsigned prefix_length, char *answer, unsigned room, unsigned *answered) {
	unsigned length = 0;
	char *frame = text_frame(text, prefix, prefix_length, &length);
	int ok = frame && link_exchange(s, kind, frame, length, answer, room, answered);
	free(frame);
	return ok;
}

int link_write(SOCKET s, char kind, const char *payload, unsigned length) {
	return send_frame(s, kind, payload, length);
}

int link_write_text(SOCKET s, char kind, const wchar_t *text, const char *prefix, unsigned prefix_length) {
	unsigned length = 0;
	char *frame = text_frame(text, prefix, prefix_length, &length);
	int ok = frame && send_frame(s, kind, frame, length);
	free(frame);
	return ok;
}

int link_read(SOCKET s, char *kind, char *payload, unsigned room, unsigned *length) {
	return receive_frame(s, kind, payload, room, length);
}

/* The prefix this host serves, as a path of the system Wine runs on: WINEPREFIX, else Wine's own name of it
 * (\??\Z:\home\user\.wine, Z: being the root of that system); none when neither says. */
unsigned link_prefix(char *out, unsigned room) {
	wchar_t v[1024];
	DWORD n = GetEnvironmentVariableW(L"WINEPREFIX", v, ARRAYSIZE(v));
	if (n == 0 || n >= ARRAYSIZE(v)) {
		n = GetEnvironmentVariableW(L"WINECONFIGDIR", v, ARRAYSIZE(v));
		if (n == 0 || n >= ARRAYSIZE(v) || _wcsnicmp(v, L"\\??\\Z:\\", 7)) {
			return 0;
		}
		memmove(v, v + 6, (n - 6 + 1) * sizeof(wchar_t));
		for (wchar_t *c = v; *c; c++) {
			*c = *c == L'\\' ? L'/' : *c;
		}
	}
	int length = WideCharToMultiByte(CP_UTF8, 0, v, -1, out, (int)room, NULL, NULL);
	return length > 0 ? (unsigned)length - 1 : 0;
}
