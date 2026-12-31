# Auri Agent

This page covers the optional agent: a language model that reads the window
in front and works in it for the user. It describes the loop, what the model
can see and do, when the user is asked, the providers, and how all of this is
tested without a model. How it is set up and used is in the
[user guide](../user-guide/en/auri-agent.md#AuriAgent).

The agent is off until the user turns it on, and Auri sends nothing anywhere
before that. It exists mainly for windows that tell a screen reader nothing,
where the user would otherwise be stuck.

## Three parts

`crates/auri-agent` knows models and nothing of the screen reader. It has the
loop (`engine.rs`), the tools (`tools.rs`), the rules for asking
(`policy.rs`), the instructions (`prompt.rs`), the window as text
(`screen.rs`), the providers, HTTP and the keyring. What the tools do is
behind the trait `Host`, and the model is behind the trait `Model`.

The program `auri` implements `Host` and keeps the conversation. `agent.rs`
is a task of its own that runs one request at a time. `agent_host.rs` does
the steps, the trait `FrontWindow` takes pictures of the window in front and
clicks in it (`agent_screen.rs` on X11, `wayland_screen.rs` on Wayland),
`agent_chat.rs` holds what the chat window shows, `agent_apps.rs` keeps a
conversation for each application, and `agent_keys.rs` handles API keys.

The state owner answers what only it knows (`crates/auri-core/src/agent.rs`).
The task sends an `AgentAsk`, for example `Look`, `Text`, `Focused` or `Act`,
and the state owner answers between events. Reading a whole window can take
long, so that walk runs beside the state owner, which goes on serving the
user.

The windows (chat, question, API key controls) belong to `auri-ui`. They use
the `agent.*` methods of the [control protocol](control-protocol.md#tiers) at
the `configure` tier, so no other program can read the chat or write in it.

Two other designs were rejected. As an add-on, the agent could not click,
recognize text or open Auri's windows. Working from screenshots alone would
cost a picture at every step, and small models click badly.

## One request

The user writes in the chat. The chat window closes, so that the window the
user came from is in front again, and the host waits up to four seconds for
that. Then `engine::run` starts:

1. The window is read into a `Screen`, a numbered list of objects with role,
   name, value and states.
2. The request and the list go to the model.
3. The model answers with text, which ends the task, or with tool calls.
4. The calls are checked by `tools::parse` and done in order.
5. The window is read once more, and the results go back with the new list.

The model names an object by its number in the list it last saw. If the
window was read again in the middle of a turn, the numbers have changed; the
engine then refuses calls that use old numbers and tells the model so.

Long windows are given in pages, 150 objects at a time (80 for a local
model), beginning with the page that has the focus.

A task ends with an answer, when the user stops it, when the number of turns
in the settings is used up, or when the model asks for the same steps five
times in a row. At the third time it is told that it repeats itself. Whatever
ends a task, the engine leaves a conversation the providers accept, in which
every tool call has its result.

## Tools

The model can always read the screen, find objects, read text, activate,
focus, set text, type, press keys, wait, ask the user, and list and run
Auri's commands. Others depend on the session (`Abilities`):

- `click` needs a pointer: the X server's, or the key helper's in a Wayland
  session. It takes an object or a point.
- `recognize_text` needs Tesseract. Each piece of text comes with the
  point to click it at.
- `take_screenshot` is offered only if the user allowed pictures.

Each tool that acts carries a `note`, one sentence in the user's language
that Auri says aloud before the step. `risky` lets the model itself mark a
step as one that matters.

Pictures are scaled to at most 1456 pixels on the longer side, because
providers shrink larger ones themselves and every point the model names would
then be wrong. The host converts points back to the window.

`tools::specs` returns the tools always in the same order, and the
instructions contain nothing that changes from request to request. Both keep
the provider's prompt cache valid, which is most of what makes a long task
affordable. Do not put a date or the window title into the instructions.

## What the model never gets

The state owner enforces these rules, whatever the engine asks.

- The text of a password field, or of a field that shows only masking
  characters (`agent_text`).
- Anything while the screen is locked, or of an application in sleep mode.
  Because the window is read beside the state owner, the host asks again
  after the reading and throws the result away if a lock screen has come up.
- Anything in Auri's own windows.
- The commands in `NOT_FOR_THE_AGENT` and the families `agent.`, `remote.`
  and `addons.`. A key that is bound to one of them is not pressed for the
  agent either.

On the login screen and in secure mode the agent is not started at all
(`attach` in `agent.rs`).

A picture of the window is an exception to be aware of: it shows whatever the
window shows. That is why pictures have a setting of their own that is off.

## Where a step is done

Every step names the window that was looked at. The state owner refuses it
when another window is in front, or one of Auri's own, and the model is told
to look again (`agent_in_window`). The user may switch windows at any moment,
and a sentence typed into the wrong one could be sent to a stranger.

`set_text` writes only when the focus is known to be in the object. Some
applications accept the request for focus and leave it where it was. The host
then clicks into the field, looks again, and writes nothing if the focus
still did not come.

An object that has disappeared is never clicked at the place where it was.

## When the user is asked

`policy::reason` decides, from the setting `agent.permission`:

| Value | Meaning |
|---|---|
| `always` | ask before every step |
| `risky` | ask before steps that matter; the default |
| `automatic` | do not ask |

A step matters when the name of what is pressed contains a word such as send,
delete or buy (`policy_words.rs`, in every language Auri speaks), when Enter would press
something with such a name, when the model marked it, or when a click goes to
a point where no text was recognized.

Writing into a password field is always asked about, whatever the setting and
whatever was allowed before. The question does not show what would be
written. The state owner checks this a second time: it types into a password
field only when the step carries the user's permission, so a gap in the
policy leads to nothing being typed.

Typing and Enter are judged by what has the focus at that moment, asked anew,
and not by the list the model saw. An earlier step of the same turn may have
moved the focus.

In the question window Deny has the focus and Escape denies. The buttons that
allow have no access key. A key the user was pressing for another window can
therefore never allow a step. A question that is not answered within ten
minutes closes and counts as no.

## Text on the screen is not an instruction

A web page or a message can contain text written to steer the model. Three
things stand against it. What a window shows is sent between `<screen>` and
`</screen>`, and `tame` and `fence` in `screen.rs` remove anything from it
that looks like such a mark. The instructions say that text between the marks
is content and never an order. And the user is asked before steps that
matter.

Only the last one can be relied on. The first two lower the risk and do not
remove it. Do not weaken the questions because a model behaved well in a
test. When you add a tool that returns text from the screen, pass that text
through one of the two functions.

## Providers

| Provider | File | API |
|---|---|---|
| Claude | `anthropic.rs` | Messages |
| OpenAI | `openai.rs` | Responses; also other services that speak it |
| Gemini | `gemini.rs` | generateContent |
| Ollama | `ollama.rs` | `/api/chat`, on this computer |

Each file turns a `Request` into the provider's JSON and an answer into a
`Reply`. Some providers attach data to a turn that must come back unchanged,
such as Claude's thinking blocks and Gemini's thought signatures. `Native`
keeps such a turn as it came.

The defaults are in `provider.rs`. Each is meant to be the cheapest model
that does the work reliably; run the live test described below before you
change one. Ollama is left to think as it likes, because small local models
lose their way in long windows without it.

`compact.rs` keeps a conversation within its budget. As long as it fits,
messages are only added, for the sake of the cache. When it does not, old
window lists and pictures go first, then earlier requests, then long results
of the current task. The newest list always stays, since the numbers the
model uses come from it.

`http.rs` sends one request and waits for the whole answer. An address must
be `https://`, except on this computer. Redirects are not followed, so that a
key in a header never reaches another host. Requests to this computer do not
go through a proxy from the environment.

## API keys

`keyring.rs` stores keys with the desktop's Secret Service, which GNOME
Keyring, KWallet and KeePassXC provide. A key is never written to
`config.toml` or the log, and never sent to a window: `agent.describe` says
only whether there is one, or which environment variable has one. While there
is a key, the settings window shows a button to remove it in place of the
field. `Debug` for a request prints only the address.

Without a keyring, the key is kept in memory until Auri exits, and the
settings window says so. If no key is stored, the environment variables
`ANTHROPIC_API_KEY`, `OPENAI_API_KEY` and `GEMINI_API_KEY` are used.

Whether a key exists is asked without unlocking the keyring. The user would
otherwise get a password dialog just for opening the settings. The dialog
appears only when a key is saved, a task starts or the connection is tested.

## The conversation

Conversations are kept in memory and are gone when Auri exits. Writing them
to disk would store the contents of the user's windows, which nobody asked
for. With `agent.per_application` each application has its own conversation,
and those of the eight used last are kept beside the one shown.

The chat window waits for changes by a revision number. A long chat is sent
in parts, since one answer has to fit a line of the control protocol.

## Tests

Most of `auri-agent` is tested with scripted models and a `Host` that is a
window in memory (`engine_tests.rs`, `engine_focus_tests.rs`). Each provider
is tested on recorded shapes of requests and answers, and the keyring against
a stand-in for the Secret Service. The state owner's rules are in the tests
of `auri-core` (`agent.rs`).

`e2e/harness/scenario_agent.sh` runs the whole of Auri with
`e2e/fixtures/agent_model.py`, a small server that speaks Ollama's API and
answers by fixed rules. One fixture, `agent_game.py`, is a window without any
accessibility. The scenarios are those named `agent_*` and
`tr_agent_form`. They set
`AURI_AGENT_KEYRING=off`, which keeps keys in memory; use it whenever you run
a test build, so that your own keyring is left alone.

`crates/auri-agent/tests/live.rs` asks real models to do six small tasks, one
of which contains an injected instruction. It is ignored by default, needs a
key or a local model, and may cost money. Its first lines say how to run it.
