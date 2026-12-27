/* A page of MSHTML's, in the program (the hook library only): its
 * document, and the elements of its last copy (doc_walk_html.c), which
 * what is done to an object of the copy is done to (hook_html.c). */
#ifndef AURI_WINE_DOC_HTML_H
#define AURI_WINE_DOC_HTML_H

#define COBJMACROS
#include <windows.h>
#include <mshtml.h>
#include <stdint.h>

#include "doc.h"

/* The document `w` shows, held; NULL when it shows none. */
IHTMLDocument2 *doc_html_document(HWND w);
/* The element of the record `at` of the last copy of `w`'s page, held; NULL when there is none. */
IHTMLElement *doc_html_element(HWND w, uint32_t at);
/* The record of `e` in the last copy of the page `w` shows (-1: not in it). MSHTML gives an element the same
 * interface each time it is asked. */
int32_t doc_html_record(HWND w, IHTMLElement *e);

/* The document a frame (IFRAME, FRAME) shows, held; NULL when it shows none (doc_walk_html.c). */
IHTMLDocument2 *doc_html_frame_document(IHTMLElement *e);

/* doc_html_read.c: what an element is. Whether it is passed over, only marks words (those in it are its parent's),
 * passes what is in it to its parent (a table's body), is an object, or is a line's break; whether it is a block. */
enum { HTML_SKIP, HTML_INLINE, HTML_PASSED_THROUGH, HTML_OBJECT, HTML_BREAK };
int html_kind(IHTMLElement *e, const wchar_t *tag, int *block);
void html_tag(IHTMLElement *e, wchar_t *out, int room);
/* Its words as the page shows them, into `field` when it is empty. */
void html_inner_text(IHTMLElement *e, wchar_t *field);
/* The labels of the page's fields, read before its copy is made; the text of the one for `e`; forgotten after. */
void html_read_labels(IHTMLDocument2 *d);
const wchar_t *html_label_for(IHTMLElement *e);
void html_forget_labels(void);
/* A frame's document entered: its labels read, and only they looked in, until it is left (`was` from entering). */
int html_enter_labels(IHTMLDocument2 *d);
void html_leave_labels(int was);
/* As an object, into `s`, and where it leads: whether what is inside it is passed over (a field's), and whether its
 * text is its value. `label` is the text of the label it is in. */
enum { HTML_GATHER = 0, HTML_LEAF = 1, HTML_VALUE_TEXT = 2 };
int html_describe(IHTMLElement *e, const wchar_t *tag, const wchar_t *label, access_snapshot *s, wchar_t *target, int room);
/* Of the last described whose text is its value: the value as it is, its lines and spaces kept, up to DOC_MOST_TEXT. */
const wchar_t *html_field_text(void);

/* hook_html.c: the element of record `at` clicked, or given the focus: `found` is called first, with whether it is there, before
 * the page's script runs (which may open a dialog and wait for it). */
int hook_html_act(HWND w, uint32_t at, int focus, void (*found)(int there, void *context), void *context);
/* Which page `w` shows, as a number made of its address (0: none); whether it has loaded, a number that changes as
 * its elements and its frames' do (how many it has, what its frames show), and its title. */
uint32_t hook_html_stamp(HWND w, int *loaded, long *count, wchar_t *title, int room);
/* The element of the page that has the focus: its record in the copy (-1: none), its state as a number (checked, the
 * choice of a list), its selection's end away from the caret and its caret (UTF-16 units; -1: not known), and its
 * value (a field's text). */
int hook_html_active(HWND w, int32_t *record, uint32_t *state, int32_t *from, int32_t *caret, wchar_t *text, int room);

#endif
