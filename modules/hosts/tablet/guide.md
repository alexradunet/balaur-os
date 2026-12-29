# The tablet: how to begin

Read this with `hx ~/guide.md`. Move with the arrows, or `j` and `k`. `Ctrl+d` and `Ctrl+u` go half a page down and up.
Leave with `:q` and Enter.

## 1. Before you fly, with a connection

```sh
balaur-apply                          # the newest version of everything; then open a new terminal
cd ~/Projects/learn-go-with-tests
go test ./...                         # compiles the library once; slow now, quick later
```

Then try it in airplane mode:

```sh
go test ./...                         # every line says ok, or "no test files"
tour                                  # section 5
hx ~/guide.md
```

If `balaur-apply` said that something could not be fetched, run it again.

What needs a connection: `claude`, `barec`, `server`, `balaur-apply`, and Go modules you have not fetched yet.

## 2. Helix in five minutes

`hx --tutor` is a lesson of half an hour. It is worth it, and it works offline.

Helix has modes. The bottom left corner names the one you are in: `NOR` (keys are commands), `INS` (you write) or `SEL`.
In Helix you first select, then act: `w` selects a word, `x` a line, and then `d` cuts it.

| Key | What it does |
| --- | --- |
| `i` | write text (insert mode) |
| `Esc` | back to normal mode |
| `:w` Enter | save |
| `:q` Enter | close; `:q!` closes without saving |
| `u`, `U` | undo, redo |
| `x` | select the line; again for the next one too |
| `d`, `y`, `p` | cut, copy, paste |
| `/word` Enter | search; `n` goes to the next one |
| `gg`, `ge` | the start and the end of the file |

`Space` and `g` begin other commands. **Press one and wait: a menu shows what can follow.**

| Key | What it does |
| --- | --- |
| `Space f` | find a file by its name |
| `Space /` | search in all files |
| `Space b` | the open files |
| `gn`, `gp` | the next and the previous open file |
| `:bc` Enter | close this file |
| `Space ?` | search in all the commands |

## 3. Your first Go program

```sh
mkdir -p ~/Projects/hello && cd ~/Projects/hello
go mod init hello
hx main.go
```

Press `i` and write:

```go
package main

func main() {
	fmt.Println("Hello from the sky")
}
```

Press `Esc`, then `:w` and Enter. Saving puts the code in order and adds `import "fmt"` by itself.

Run it without leaving Helix: `:sh go run .` and Enter shows what it prints. Or press `Ctrl+z` for the terminal, and
type `fg` to come back:

```sh
go run .                              # compile and run
go build && ./hello                   # make a program, and start it
```

While you write Go:

| Key | What it does |
| --- | --- |
| `Space k` | what is this? |
| `gd` | go to where it is defined; `Ctrl+o` comes back |
| `gr` | where it is used |
| `]d`, `[d` | the next and the previous problem |
| `Space d` | the list of problems |
| `Space a` | what can be done about it |
| `Space r` | rename it everywhere |
| `Ctrl+c` | make the line a comment, or not |

In a terminal, `go doc strings` and `go doc fmt.Printf` are the manual.

## 4. Tests

A test is in a file that ends in `_test.go`, in a function that begins with `Test`.

```sh
go test                               # the tests of this folder
go test -v                            # and what each one says
go test -run TestHello                # only this one
go test ./...                         # those of the folders below too
```

In Helix: `:sh go test`.

There is no debugger here: it does not work on Android. Print with `fmt.Println`, or write a test.

## 5. What to learn from

Begin with the tour, then the book.

**The Go tour**: short lessons in the browser, which run on the tablet itself.

```sh
tour
```

Open <http://127.0.0.1:3999> in the browser. Leave the terminal open meanwhile; `Ctrl+c` ends it. If the page stops
answering, Android has put the terminal to sleep: hold a wakelock, from the terminal's notification.

**Learn Go with Tests**: a whole book, with the code of each chapter.

```sh
cd ~/Projects/learn-go-with-tests
hx SUMMARY.md                       # the chapters; begin with hello-world.md
```

`gf` with the cursor on a file's name opens it. Write your own answers in a folder of their own, such as
`~/Projects/hello`; the book's are in folders with the chapter's name.

**GoBooks**, in `~/Projects/GoBooks/README.md`, is only a list of books with links, for when you are online.

## 6. The terminal

| Command | What it does |
| --- | --- |
| `y` | files (Yazi): arrows to move, Enter to open, `q` to leave |
| `cd FOLDER`, `ls`, `clear` | go to a folder, list it, clear the screen |
| `Tab` | completes what you are typing |
| `Ctrl+c` | stops the program that runs |
| `lazygit` | Git, in a window |

## 7. With a connection again

```sh
claude                                # Claude Code; it asks you to log in the first time
server                                # a terminal on the server
vault-sync                            # bring ~/Vault into step now
balaur-apply                          # the newest version
nix-on-droid rollback                 # back to the version before, if something broke
```

`barec` needs the vault first: `vault-sync key`, put that key in `modules/ssh.nix`, and once the server has it,
`vault-sync join alex@server`.
