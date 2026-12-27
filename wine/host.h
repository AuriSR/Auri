/* What the host's files share of it (host.c, host_desktops.c, host_marks.c). */
#ifndef AURI_WINE_HOST_H
#define AURI_WINE_HOST_H

#include <windows.h>

/* Whether a program is one of Wine's own, or a host: not the user's. */
int host_is_wine_own(const wchar_t *exe);

/* The name of the desktop the host runs on. */
void host_desktop(wchar_t name[64]);
/* The mutex that one host holds on `desktop`. */
void host_one_name(const wchar_t *desktop, wchar_t out[96]);
/* A host started on each desktop of the user's window station that has none (by the host on Default). */
void host_serve_desktops(void);
/* Whether a program of the user's has a window on the host's desktop. */
int host_users_window_here(void);

/* What NVDA's client gets when no screen reader serves it. */
#define HOST_GONE RPC_S_SERVER_UNAVAILABLE
/* How long a call waits for SSML to be spoken, or for its next mark: Auri answers within a minute and a second. */
#define SPOKEN_WAIT_MS 65000
/* What comes before SSML to Auri: whether asynchronous, the priority, the symbol level. False for a level or a
 * priority NVDA does not have, as NVDA refuses them. */
int host_ssml_head(int symbol_level, int priority, int asynchronous, char head[3]);
/* A call waits on `link` (for speech to end, or for its next mark), and no longer. */
void host_wait_begins(UINT_PTR link);
void host_wait_ends(UINT_PTR link);
/* The host leaves: the calls waiting end now, answered (a program's call that the host leaves unanswered fails
 * with an exception in it), within `within_ms`. */
void host_end_waits(DWORD within_ms);
/* The property of NVDA's window that tells Auri's client library this host tells marks (AuriMarks). */
#define HOST_TELLS_MARKS L"AuriTellsMarks"

#endif
