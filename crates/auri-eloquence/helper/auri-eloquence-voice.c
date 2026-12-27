/* auri-eloquence-voice: Eloquence's library (libeci.so, as OpenEVV builds
 * it) speaking one message for Auri. The library is loaded as the program
 * runs, by the interface IBM published for it (ECI); nothing of it is
 * needed to build this.
 *
 *   auri-eloquence-voice LIBRARY list
 *       writes a line for each voice of each language it has: the number of
 *       the language, that of the voice (1 to 8), and the eight parameters
 *       of the voice, apart by spaces
 *   auri-eloquence-voice LIBRARY speak
 *       speaks what it reads, and ends
 *
 * What is read from the standard input, until its end, in order (all
 * numbers little-endian, u32 or i32):
 *   'P' which value   a parameter of the engine (eciSetParam)
 *   'C' voice         the voice of the language to speak in (eciCopyVoice)
 *   'V' which value   a parameter of the voice (eciSetVoiceParam)
 *   'D' volume n path a dictionary of the language set, n bytes of path
 *   'T' n text        text in the language's character set, n bytes
 *   'M' mark          a mark, between the text before and after it
 * What is written to the standard output:
 *   'R' u32           the rate of the sound, in samples a second; first, once
 *   'A' u32 n, n*i16  sound, one channel
 *   'M' u32           a mark: the sound before it is written, that after it not yet
 * It speaks once all was read, and ends when that is done or as soon as
 * nothing reads it. Started before there is a message, it waits for one
 * with the library loaded, and the language and its dictionaries in force.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

/* The most of a message, or of a path, read at once. */
#define MOST_TEXT (4 * 1024 * 1024)
#define MOST_PATH 4096
/* Samples the library hands over at a time. */
#define BUFFER 2048
#define MOST_LANGUAGES 64
#define VOICES 8
#define VOICE_PARAMS 8

/* The interface's own numbers. */
enum { PARAM_RATE = 5, PARAM_LANGUAGE = 9 };
enum { MESSAGE_SOUND = 0, MESSAGE_INDEX = 2 };
enum { DATA_PROCESSED = 1, DATA_ABORT = 2 };

typedef void *Engine;
typedef void *Dictionary;
typedef int (*Callback)(Engine, int, int, void *);

static struct {
	Engine (*NewEx)(int);
	int (*GetAvailableLanguages)(unsigned *, int *);
	void (*RegisterCallback)(Engine, Callback, void *);
	int (*SetOutputBuffer)(Engine, int, short *);
	int (*SetParam)(Engine, int, int);
	int (*GetParam)(Engine, int);
	int (*CopyVoice)(Engine, int, int);
	int (*GetVoiceParam)(Engine, int, int);
	int (*SetVoiceParam)(Engine, int, int, int);
	int (*AddText)(Engine, const char *);
	int (*InsertIndex)(Engine, int);
	int (*Synthesize)(Engine);
	int (*Synchronize)(Engine);
	Dictionary (*NewDict)(Engine);
	int (*SetDict)(Engine, Dictionary);
	int (*LoadDict)(Engine, Dictionary, int, const char *);
} eci;

static short g_buffer[BUFFER];
static int g_broken;

static int loaded(const char *path) {
	void *library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
	if (!library) {
		return 0;
	}
	struct { const char *name; void **where; } calls[] = {
		{"eciNewEx", (void **)&eci.NewEx},
		{"eciGetAvailableLanguages", (void **)&eci.GetAvailableLanguages},
		{"eciRegisterCallback", (void **)&eci.RegisterCallback},
		{"eciSetOutputBuffer", (void **)&eci.SetOutputBuffer},
		{"eciSetParam", (void **)&eci.SetParam},
		{"eciGetParam", (void **)&eci.GetParam},
		{"eciCopyVoice", (void **)&eci.CopyVoice},
		{"eciGetVoiceParam", (void **)&eci.GetVoiceParam},
		{"eciSetVoiceParam", (void **)&eci.SetVoiceParam},
		{"eciAddText", (void **)&eci.AddText},
		{"eciInsertIndex", (void **)&eci.InsertIndex},
		{"eciSynthesize", (void **)&eci.Synthesize},
		{"eciSynchronize", (void **)&eci.Synchronize},
		{"eciNewDict", (void **)&eci.NewDict},
		{"eciSetDict", (void **)&eci.SetDict},
		{"eciLoadDict", (void **)&eci.LoadDict},
	};
	for (size_t i = 0; i < sizeof(calls) / sizeof(calls[0]); i++) {
		*calls[i].where = dlsym(library, calls[i].name);
		if (!*calls[i].where) {
			return 0;
		}
	}
	return 1;
}

static void put_u32(uint32_t v) {
	unsigned char b[4] = {v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF};
	if (fwrite(b, 1, 4, stdout) != 4) {
		g_broken = 1;
	}
}

static void put_tag(char tag) {
	if (fputc(tag, stdout) == EOF) {
		g_broken = 1;
	}
}

static int told(Engine engine, int message, int value, void *data) {
	(void)engine;
	(void)data;
	if (message == MESSAGE_SOUND && value > 0 && value <= BUFFER) {
		static unsigned char bytes[2 * BUFFER];
		for (int i = 0; i < value; i++) {
			uint16_t s = (uint16_t)g_buffer[i];
			bytes[2 * i] = s & 0xFF;
			bytes[2 * i + 1] = s >> 8;
		}
		put_tag('A');
		put_u32((uint32_t)value);
		if (fwrite(bytes, 2, (size_t)value, stdout) != (size_t)value) {
			g_broken = 1;
		}
	} else if (message == MESSAGE_INDEX) {
		put_tag('M');
		put_u32((uint32_t)value);
	} else {
		return DATA_PROCESSED;
	}
	if (fflush(stdout) == EOF) {
		g_broken = 1;
	}
	/* Nobody reads it any more: stopped. */
	return g_broken ? DATA_ABORT : DATA_PROCESSED;
}

/* The rate of the sound, by the number of the engine's parameter for it. */
static uint32_t rate_of(int number) {
	static const uint32_t rates[] = {8000, 11025, 22050, 16000, 32000, 44100, 48000};
	return number >= 0 && (size_t)number < sizeof(rates) / sizeof(rates[0]) ? rates[number] : 11025;
}

/* The languages of the library; how many. */
static int languages(unsigned *found) {
	int count = MOST_LANGUAGES;
	if (eci.GetAvailableLanguages(found, &count) != 0 || count < 0) {
		return 0;
	}
	return count > MOST_LANGUAGES ? MOST_LANGUAGES : count;
}

static int list(void) {
	unsigned found[MOST_LANGUAGES];
	int count = languages(found);
	Engine engine = count > 0 ? eci.NewEx((int)found[0]) : NULL;
	if (!engine) {
		return 2;
	}
	for (int l = 0; l < count; l++) {
		if (l > 0 && eci.SetParam(engine, PARAM_LANGUAGE, (int)found[l]) < 0) {
			continue;
		}
		for (int voice = 1; voice <= VOICES; voice++) {
			printf("%u %d", found[l], voice);
			for (int which = 0; which < VOICE_PARAMS; which++) {
				printf(" %d", eci.GetVoiceParam(engine, voice, which));
			}
			putchar('\n');
		}
	}
	return fflush(stdout) == EOF ? 3 : 0;
}

static int read_all(void *to, size_t size) {
	return fread(to, 1, size, stdin) == size;
}

static int read_u32(uint32_t *v) {
	unsigned char b[4];
	if (!read_all(b, 4)) {
		return 0;
	}
	*v = (uint32_t)b[0] | (uint32_t)b[1] << 8 | (uint32_t)b[2] << 16 | (uint32_t)b[3] << 24;
	return 1;
}

/* A text of its own length before it, ended by a zero; NULL when it is not all there. */
static char *read_text(size_t most) {
	uint32_t size;
	if (!read_u32(&size) || size > most) {
		return NULL;
	}
	char *text = malloc((size_t)size + 1);
	if (text && !read_all(text, size)) {
		free(text);
		return NULL;
	}
	if (text) {
		text[size] = 0;
	}
	return text;
}

/* The dictionary file at `path`, as one the library reads whole: it leaves
 * out a last line that has no line end, so the copy it is given has one. */
static void load_dictionary(Engine engine, Dictionary dictionary, int volume, const char *path) {
	FILE *from = fopen(path, "rb");
	int copy = memfd_create("dictionary", MFD_CLOEXEC);
	char block[65536], name[64];
	size_t got;
	int whole = from && copy >= 0;
	while (whole && (got = fread(block, 1, sizeof(block), from)) > 0) {
		whole = write(copy, block, got) == (ssize_t)got;
	}
	if (whole && write(copy, "\r\n", 2) == 2) {
		snprintf(name, sizeof(name), "/proc/self/fd/%d", copy);
		if (eci.LoadDict(engine, dictionary, volume, name) != 0) {
			fprintf(stderr, "%s: not a dictionary Eloquence reads\n", path);
		}
	}
	if (from) {
		fclose(from);
	}
	if (copy >= 0) {
		close(copy);
	}
}

/* Everything that is read, handed to the engine; 0 when it was cut off or is none of it. */
static int read_message(Engine engine) {
	Dictionary dictionary = NULL;
	for (int tag = getchar(); tag != EOF; tag = getchar()) {
		uint32_t which, value;
		char *text;
		switch (tag) {
		case 'P':
			if (!read_u32(&which) || !read_u32(&value)) {
				return 0;
			}
			eci.SetParam(engine, (int)which, (int)value);
			if (which == PARAM_LANGUAGE) {
				/* A dictionary is its language's own. */
				dictionary = NULL;
			}
			break;
		case 'C':
			if (!read_u32(&which)) {
				return 0;
			}
			eci.CopyVoice(engine, (int)which, 0);
			break;
		case 'V':
			if (!read_u32(&which) || !read_u32(&value)) {
				return 0;
			}
			eci.SetVoiceParam(engine, 0, (int)which, (int)value);
			break;
		case 'D':
			if (!read_u32(&which) || !(text = read_text(MOST_PATH))) {
				return 0;
			}
			if (!dictionary && (dictionary = eci.NewDict(engine))) {
				eci.SetDict(engine, dictionary);
			}
			if (dictionary) {
				load_dictionary(engine, dictionary, (int)which, text);
			}
			free(text);
			break;
		case 'T':
			if (!(text = read_text(MOST_TEXT))) {
				return 0;
			}
			eci.AddText(engine, text);
			free(text);
			break;
		case 'M':
			if (!read_u32(&which)) {
				return 0;
			}
			eci.InsertIndex(engine, (int)which);
			break;
		default:
			return 0;
		}
	}
	return 1;
}

static int speak(void) {
	unsigned found[MOST_LANGUAGES];
	Engine engine = languages(found) > 0 ? eci.NewEx((int)found[0]) : NULL;
	if (!engine) {
		return 2;
	}
	eci.RegisterCallback(engine, told, NULL);
	if (!eci.SetOutputBuffer(engine, BUFFER, g_buffer)) {
		return 2;
	}
	if (!read_message(engine)) {
		return 4;
	}
	put_tag('R');
	put_u32(rate_of(eci.GetParam(engine, PARAM_RATE)));
	if (eci.Synthesize(engine)) {
		eci.Synchronize(engine);
	}
	if (fflush(stdout) == EOF) {
		g_broken = 1;
	}
	return g_broken ? 3 : 0;
}

int main(int argc, char **argv) {
	if (argc != 3) {
		return 64;
	}
	if (!loaded(argv[1])) {
		const char *why = dlerror();
		fprintf(stderr, "%s\n", why ? why : argv[1]);
		return 1;
	}
	int done = !strcmp(argv[2], "list") ? list() : !strcmp(argv[2], "speak") ? speak() : 64;
	/* Let go at once: what the library holds goes with the program. */
	fflush(stdout);
	_exit(done);
}
