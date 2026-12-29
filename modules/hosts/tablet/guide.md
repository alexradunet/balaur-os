# The tablet: how to begin

Read this with `nvim ~/guide.md`. Move with the arrows, or `j` and `k`. `Ctrl+d` and `Ctrl+u` go half a page down and up.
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
nvim ~/guide.md
```

If `balaur-apply` said that something could not be fetched, run it again.

What needs a connection: `claude`, `barec`, `server`, `balaur-apply`, and Go modules you have not fetched yet.

## 2. Neovim in five minutes

`nvim +Tutor` is a lesson of half an hour. It is worth it, and it works offline.

Neovim has modes. The bottom left corner names the one you are in.

| Key | What it does |
| --- | --- |
| `i` | write text (insert mode) |
| `Esc` | back to normal mode, where keys are commands |
| `:w` Enter | save |
| `:q` Enter | close; `:q!` closes without saving |
| `u`, `Ctrl+r` | undo, redo |
| `dd`, `yy`, `p` | cut a line, copy a line, paste |
| `v` | select; then `y` copies and `d` cuts |
| `/word` Enter | search; `n` goes to the next one |
| `gg`, `G` | the start and the end of the file |

`Space` begins most other commands. **Press it and wait: a menu shows what can follow.**

| Key | What it does |
| --- | --- |
| `Space Space` | find a file by its name |
| `Space /` | search in all files |
| `Space e` | the tree of files |
| `Shift+h`, `Shift+l` | the previous and the next open file |
| `Space b d` | close this file |
| `Ctrl+h`, `Ctrl+l` | the window to the left, to the right |
| `Space g g` | Git (lazygit); `q` leaves it |
| `Space q q` | leave Neovim |

## 3. Your first Go program

```sh
mkdir -p ~/Projects/hello && cd ~/Projects/hello
go mod init hello
nvim main.go
```

Press `i` and write:

```go
package main

func main() {
	fmt.Println("Hello from the sky")
}
```

Press `Esc`, then `:w` and Enter. Saving puts the code in order and adds `import "fmt"` by itself.

`Ctrl+/` opens a terminal below, and closes it again. In it:

```sh
go run .                              # compile and run
go build && ./hello                   # make a program, and start it
```

While you write Go:

| Key | What it does |
| --- | --- |
| `K` | what is this? |
| `gd` | go to where it is defined; `Ctrl+o` comes back |
| `gr` | where it is used |
| `]d`, `[d` | the next and the previous problem |
| `Space c d` | the whole text of the problem on this line |
| `Space c a` | what can be done about it |
| `Space c r` | rename it everywhere |

In a terminal, `go doc strings` and `go doc fmt.Printf` are the manual.

## 4. Tests

A test is in a file that ends in `_test.go`, in a function that begins with `Test`. In that file:

| Key | What it does |
| --- | --- |
| `Space t r` | run the test under the cursor |
| `Space t t` | run all the tests of the file |
| `Space t s` | the list of tests, with what passed |
| `Space t o` | what the test printed |

In a terminal: `go test`, or `go test -v` for more.

The debugger (`Space d`) does not work on Android. Print with `fmt.Println`, or write a test.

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
nvim SUMMARY.md                       # the chapters; begin with hello-world.md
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
