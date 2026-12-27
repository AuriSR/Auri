/*
 * SSML spoken with its marks told as they are reached, for Auri's own client
 * library (client.c): NVDA calls its client back for each mark during
 * speakSsml (onSsmlMarkReached), which Wine's RPC cannot, so the library
 * starts the speaking (speakSsmlMarked) and asks for each mark in turn
 * (nextMark) on calls of its own.
 *
 * Each speaking has a connection to Auri of its own: SSML goes as `M` (the
 * head speakSsml sends, then the SSML), and Auri answers `K` with a mark's
 * name as it is reached, then `Y` once all has been spoken, one byte 1 when it
 * was stopped.
 */
#include "link.h"
#include "host.h"
#include "nvda_controller.h"

#include <string.h>

/* Speakings at once, and how long one is kept that its program no longer asks about. */
#define MOST_SPEAKINGS 16
#define KEPT_MS (SPOKEN_WAIT_MS + 5000)
#define MARK_ROOM 1024

static struct {
	SOCKET link;
	unsigned long call;
	DWORD asked;
} g_speakings[MOST_SPEAKINGS];
static SRWLOCK g_lock = SRWLOCK_INIT;
static unsigned long g_calls;
/* The connections calls wait on now (for speech to end, or its next mark), ended as the host leaves. */
static SOCKET g_waits[MOST_SPEAKINGS * 2];
static volatile LONG g_ending;

void host_wait_begins(SOCKET link) {
	AcquireSRWLockExclusive(&g_lock);
	for (int i = 0; i < (int)ARRAYSIZE(g_waits); i++) {
		if (!g_waits[i]) {
			g_waits[i] = link;
			break;
		}
	}
	ReleaseSRWLockExclusive(&g_lock);
	/* One that begins as the host leaves ends at once. */
	if (InterlockedCompareExchange(&g_ending, 0, 0)) {
		shutdown(link, SD_BOTH);
	}
}

void host_wait_ends(SOCKET link) {
	AcquireSRWLockExclusive(&g_lock);
	for (int i = 0; i < (int)ARRAYSIZE(g_waits); i++) {
		if (g_waits[i] == link) {
			g_waits[i] = 0;
			break;
		}
	}
	ReleaseSRWLockExclusive(&g_lock);
}

void host_end_waits(DWORD within_ms) {
	InterlockedExchange(&g_ending, 1);
	int waiting = 1;
	for (DWORD began = GetTickCount(); waiting && GetTickCount() - began < within_ms; Sleep(waiting ? 20 : 0)) {
		waiting = 0;
		AcquireSRWLockExclusive(&g_lock);
		for (int i = 0; i < (int)ARRAYSIZE(g_waits); i++) {
			if (g_waits[i]) {
				shutdown(g_waits[i], SD_BOTH);
				waiting = 1;
			}
		}
		ReleaseSRWLockExclusive(&g_lock);
	}
	/* The calls' answers sent back before the host goes. */
	Sleep(100);
}

/* Make room for a speaking: those not asked about for long are let go. The lock is held. */
static int room_for(SOCKET link, unsigned long *call) {
	int free_at = -1;
	for (int i = 0; i < MOST_SPEAKINGS; i++) {
		if (g_speakings[i].call && GetTickCount() - g_speakings[i].asked > KEPT_MS) {
			closesocket(g_speakings[i].link);
			g_speakings[i].call = 0;
		}
		if (!g_speakings[i].call && free_at < 0) {
			free_at = i;
		}
	}
	if (free_at < 0) {
		return 0;
	}
	/* Never 0, which marks a place free. */
	if (++g_calls == 0) {
		++g_calls;
	}
	*call = g_calls;
	g_speakings[free_at].link = link;
	g_speakings[free_at].call = *call;
	g_speakings[free_at].asked = GetTickCount();
	return 1;
}

error_status_t __stdcall auri_speakSsmlMarked(const wchar_t *ssml, const SYMBOL_LEVEL symbolLevel, const SPEECH_PRIORITY priority, unsigned long *call) {
	char head[3];
	if (!host_ssml_head(symbolLevel, priority, 0, head)) {
		return ERROR_INVALID_PARAMETER;
	}
	SOCKET link = link_open(SPOKEN_WAIT_MS);
	if (link == INVALID_SOCKET) {
		return HOST_GONE;
	}
	if (!link_write_text(link, 'M', ssml, head, 3)) {
		closesocket(link);
		return HOST_GONE;
	}
	AcquireSRWLockExclusive(&g_lock);
	int kept = room_for(link, call);
	ReleaseSRWLockExclusive(&g_lock);
	if (!kept) {
		closesocket(link);
		return ERROR_BUSY;
	}
	return 0;
}

/* The speaking named `call`, taken out of the table while it is waited on (its program asks for one mark at a time). */
static SOCKET take(unsigned long call) {
	SOCKET link = INVALID_SOCKET;
	AcquireSRWLockExclusive(&g_lock);
	for (int i = 0; i < MOST_SPEAKINGS && call; i++) {
		if (g_speakings[i].call == call) {
			link = g_speakings[i].link;
			g_speakings[i].call = 0;
			break;
		}
	}
	ReleaseSRWLockExclusive(&g_lock);
	return link;
}

static void put_back(SOCKET link, unsigned long call) {
	AcquireSRWLockExclusive(&g_lock);
	for (int i = 0; i < MOST_SPEAKINGS; i++) {
		if (!g_speakings[i].call) {
			g_speakings[i].link = link;
			g_speakings[i].call = call;
			g_speakings[i].asked = GetTickCount();
			link = INVALID_SOCKET;
			break;
		}
	}
	ReleaseSRWLockExclusive(&g_lock);
	if (link != INVALID_SOCKET) {
		closesocket(link);
	}
}

error_status_t __stdcall auri_nextMark(unsigned long call, wchar_t mark[MARK_ROOM]) {
	mark[0] = 0;
	SOCKET link = take(call);
	if (link == INVALID_SOCKET) {
		return ERROR_INVALID_HANDLE;
	}
	char kind = 0, said[4 * MARK_ROOM];
	unsigned length = 0;
	host_wait_begins(link);
	int read = link_read(link, &kind, said, sizeof(said), &length);
	host_wait_ends(link);
	if (!read || InterlockedCompareExchange(&g_ending, 0, 0)) {
		closesocket(link);
		return HOST_GONE;
	}
	if (kind == 'K') {
		int n = MultiByteToWideChar(CP_UTF8, 0, said, (int)(length < sizeof(said) ? length : sizeof(said)), mark, MARK_ROOM - 1);
		mark[n > 0 ? n : 0] = 0;
		put_back(link, call);
		return 0;
	}
	closesocket(link);
	if (kind != 'Y') {
		return HOST_GONE;
	}
	/* What NVDA answers a wait that a cancel ended. */
	return length >= 1 && said[0] ? ERROR_CANCELLED : ERROR_NO_MORE_ITEMS;
}
