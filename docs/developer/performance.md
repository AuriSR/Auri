# Performance

This page covers how fast Auri has to be, how to measure it, what has turned
out to be expensive, and how the code avoids that cost.

A blind user waits for speech after every key. A delay of a tenth of a second
is noticeable on each one, and people who read fast press the next key before
the last sentence has begun. What matters is therefore the time from a key or
an event to the first word, and above all how it behaves when a page is large
or a program is slow.

## Where the time goes

Almost none of it is spent in Auri. An announcement is a few dozen questions to
the application, each a round trip over D-Bus, and very little work of Auri's
own to decide what to say. The application answers on its main thread, one
question after another, between its own work.

Three things follow. The number of round trips made one after the other decides
the time, so questions that do not depend on each other are sent together. One
question that is slow for the application costs more than twenty quick ones.
And work saved inside Auri rarely shows, so measure before you optimize it.

As a rough guide, on a developer's machine: an ordinary question takes a few
tenths of a millisecond at most. A focus change is ready to speak 2 to 6
milliseconds after the event, in GTK 4 up to 15. A key in browse mode takes
about 3 milliseconds on an ordinary page. These numbers are for recognizing
that something is wrong by a factor of ten; they are no promise for another
machine.

## The budgets in the code

| What | Limit | Where |
|---|---|---|
| One question to an application | 800 ms | `--call-timeout-ms` |
| A question to a program that may be starting | 300 ms | `PROBE_DEADLINE` in `provider.rs` |
| A search or a walk through a window | two deadlines | `WALK_DEADLINES` in `provider.rs` |
| A formula put into words | 3 s | `ANSWER` in `auri-math` |
| Focus during a flood of signals, 95th percentile | 50 ms | `e2e/run.sh` |

The first four are upper bounds for broken programs, not goals. When the
elements of a page cannot all be checked in time, the search returns an error
rather than the part it finished. A list that was cut short would make Auri
say "no next heading" where there is one.

## Measuring

### The statistics file

`auri run --stats-file FILE` writes a JSON file when Auri exits. The fields
used most:

- `event_to_speech_request_ms`: median, 95th percentile and maximum of the time
  from an event or key to the moment the text is handed to the speech backend
- `event_to_speech_request_samples_ms`: the first thousand of them in order;
  the first one waits for the greeting and is best left out
- `accessibility_calls`: questions asked
- `call_timeouts` and `calls_failed_fast`: missed deadlines, and questions not
  asked because of one
- `signals`, `events_received` and `events_shed`: what came over the bus, what
  reached the queue, and what was dropped from it

The number of calls is the most useful one. It depends far less on the machine
and its load than the times do, and a change that raises it will be slower
somewhere.

The measured time ends when the synthesizer gets the text. What follows, until
sound comes out, belongs to the synthesizer and the sound server;
`auri speech-test` prints how long the synthesizer takes to begin. It makes a
sound.

Most end-to-end scenarios write such a file to `e2e/results/`.

### Comparing two builds

`e2e/timing.sh BASE_BIN NEW_BIN [RUNS]` runs both builds with the same keys in
isolated sessions, in turn, so that a change in the machine's load hits both.
It covers an article, a page of 15,000 objects and a table in Chromium, and the
widgets of GTK 3 and Qt 6, and prints medians and call counts:

    cp target/release/auri /tmp/auri-base
    # make the change, build again
    e2e/timing.sh /tmp/auri-base target/release/auri

Compile and test nothing else meanwhile. A build running beside it changes the
results more than most code changes do.

### Finding a slow question

With `--log-level trace` every question is logged as "accessibility call", with
the application, the path, the method and the time in microseconds. A property
is logged by name in the line "property asked" before it. In an end-to-end
scenario set `AURI_LOG=trace` and read `e2e/results/<name>.log`.

Look for three patterns: the same question about the same object more than once
for one key, a chain of questions each sent after the last was answered, and
single questions of more than a few milliseconds.

These lines do not contain the answers. There are many of them and writing them
takes time, so do not take latencies from the same run.

## What turned out to be expensive

Browsers answer most questions quickly, with a few exceptions that decide how
browse mode is written:

- `GetChildren` on an object with many children. Chromium needs 40 milliseconds
  for 2,000 of them, against 0.3 for an ordinary answer.
- Matching queries over a whole document (`Collection.GetMatches`). For a page
  of 15,000 objects they take between 2 and 50 milliseconds.
- Questions about every element of a kind. A page can have thousands of links,
  and asking each whether it really is one takes longer than finding them.
- Climbing from an object to the top of the page. A page nested 30 deep is 30
  round trips when each parent is asked after the last.

GTK 4 takes longer than GTK 3 for the same control, because its names and
values have to be put together from several objects.

Inside Auri two things stood out. One regular expression made of all the
symbols of a language, more than 4,000, took 12 megabytes for each language.
And the graphics drivers loaded by a GTK window took about 100 megabytes and
50 threads, for windows that are hidden most of the time.

## Asking less

These patterns are used throughout. Look for one that fits before you invent
another.

Decide before you ask. The first lines of an event handler compare node
identities, and in a flood of events that is all that runs. See
[handling an event](events-and-presentation.md#handling-an-event).

Ask together what does not depend on each other. `read()` in `provider.rs`
sends the seven basic questions about an object at once. `elements.rs` checks
elements in batches of 100. More at once would ask a slow application for more
than it can answer within one deadline.

Ask ahead where the answer can be guessed. While Auri climbs to the top of a
page, `walk.rs` also asks the objects that were above the last position, since
they are usually the same ones. Every object is still asked now, so an old
position costs a wasted question and never a wrong answer.

Remember an answer for one walk. `walk_memo.rs` keeps the children, roles and
texts that were read during one step through a page, and forgets them at its
end. Nothing has to be invalidated.

Reuse a search for a moment. The headings found for H are used again when H is
pressed within 800 milliseconds (`nav_found.rs`). Only an element that is still
there is taken from them, and "no next heading" is never said from them.

Check only the element that matters. `find_likely` returns the elements that
are probably links; `is_of_kind` then checks the one that Auri goes to, not all
of them.

Drop work that is out of date. The reads for a focus announcement end as soon
as another object gets the focus.

What Auri does not do is keep answers for longer. Toolkits do not report every
change, and a browser may change an attribute without a signal. A cached name
would sometimes be wrong, and nobody would know when. There is an experimental
copy of web pages, switched on with `AURI_PAGE_COPY=1`; it answers in under a
millisecond and is off for this reason. See
[browse mode](browse-mode.md#the-optional-copy).

Direct connections to applications, without the bus daemon in between, were
tried too. They save about a hundredth of a millisecond for each call, and lose
the order between signals and answers.

## Memory

A screen reader runs all day beside everything else, so memory should not grow
with use. Every table that is filled from outside has a limit: retired object
paths, the output log, the processes of applications, formulas. Give a new one
a limit as well, and say in a comment what happens when it is reached.

Data that is large and seldom needed is loaded late or not kept:

- The symbol files of all languages are compressed inside the program and
  unpacked when a language is first used. At most six languages stay ready
  (`KEPT_READY` in `pronouncer.rs`).
- Simple symbols are looked up in a map. Only the few that need context are
  regular expressions.
- MathCAT, the library that reads formulas, loads its rules with the first
  formula.
- `auri-ui` is started with `GSK_RENDERER=cairo` and `GDK_DISABLE=gl,vulkan`,
  which keeps the graphics drivers out. A value the user has set is respected.

To see where memory goes, run Auri under a heap profiler such as heaptrack. The
release build keeps line tables, so the results name functions and lines. Start
it with `--speech recording` in an isolated session, see
[testing](testing.md), or it will speak over your own screen reader.

## Keeping it fast

A regression in the number of questions can be caught without measuring time.
`MockProvider` counts reads, and tests in `crates/auri-core/tests` compare the
count: `snapshot_calls` for objects, `text_reads` for texts, `searches_asked`
for searches through a page. When you remove a round trip, add such a test.

`e2e/run.sh` guards the two extremes. One scenario hangs an application and
allows between 1 and 64 missed deadlines. Another sends at least 500,000
signals and requires that none is dropped from the queue and that focus is
still announced within the budget above.
