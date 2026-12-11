# look

## What

The renderer shipped with balaur: it draws the model's replies, the tool calls that run
without a question, and what the tools return. When a conversation is shown again (as balaur
starts, and after `/resume`), it also draws what you typed: bold, after the mark of the prompt. balaur's own drawing shows a reply as raw
text; this one styles Markdown line by line (headings, bold, inline code, code blocks, lists,
quotes) and leaves a table or a link as typed. Its colours and marks are settings in
`look.conf`, where the model's reasoning can also be hidden.

Three files do the work:

- `render` is what balaur runs: jq joins the events into lines and hands them to awk.
- `look.awk` styles each line when it is whole. It never goes back on the screen.
- `look.conf` holds the settings, one on a line.

`prompt.md` tells the model that Markdown is drawn.

What a renderer may and may not do is in the `extensions` skill ("A renderer"). In short:
balaur lets through styles and the 16 colours and shows every other escape code as text, it
draws the question it asks you and the call that question is about by itself, and when a
renderer fails it draws plainly.

## Change the look

The shipped folder is root's. Make your own copy under another name, change it, check it and
plug it in; the last renderer found draws, and yours come after the shipped one:

    mkdir -p ~/.balaur/extensions.off ~/.balaur/extensions
    cp -r /usr/local/share/balaur/extensions/look ~/.balaur/extensions.off/my-look
    cd ~/.balaur/extensions.off/my-look
    rm prompt.md          # the shipped one already tells the model; keep it only if yours differs
    vi look.conf          # or look.awk, for more than colours and marks
    ./check               # it also says when look.conf names a setting that does not exist
    mv ~/.balaur/extensions.off/my-look ~/.balaur/extensions/

Try a change by hand before plugging it in:

    printf '%s\n' '{"type":"text","text":"# Title\nSome **bold** text.\n"}' | ./render

To go back, move your folder out again: `mv ~/.balaur/extensions/my-look ~/.balaur/extensions.off/`.

## Test

    ~/balaur-os/extensions/look/check

## Needs

`jq`, and `awk`, `sed`, `head` and `tr` from BusyBox. Nothing outside this folder.

## Remove

Nothing to undo: delete the folder (as root, from `/usr/local/share/balaur/extensions`,
through `doas balaur-ship` after removing it from the repository). balaur then draws plainly
again, and its instructions tell the model that Markdown is not rendered.
