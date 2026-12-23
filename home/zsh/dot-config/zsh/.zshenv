typeset -U PATH path

export ELAN_HOME=$HOME/.local/xdg-launch/.elan
PATH="$HOME/.local/state/nix/profile/bin:$ELAN_HOME/bin:$PATH"
PATH="$HOME/.local/share/go/bin:$HOME/.local/share/cargo/bin:$HOME/.local/share/npm/bin:$PATH"

[ "$TERM" = "xterm-kitty" ] && alias ssh="kitten ssh"

# LOCAL PREFIX
PATH="$HOME/.local/bin:$PATH"
# export LD_LIBRARY_PATH="$HOME/.local/lib:$LD_LIBRARY_PATH"
# export PKG_CONFIG_PATH="$HOME/.local/lib/pkgconfig:$PKG_CONFIG_PATH"

export PATH

# XDG paths
export XDG_DATA_HOME=${XDG_DATA_HOME:="$HOME/.local/share"}
export XDG_CACHE_HOME=${XDG_CACHE_HOME:="$HOME/.cache"}
export XDG_CONFIG_HOME=${XDG_CONFIG_HOME:="$HOME/.config"}
export XDG_SCREENSHOTS_DIR="$HOME/pictures/screenshots"

# https://nixos.wiki/wiki/Locales
export LOCALE_ARCHIVE=/usr/lib/locale/locale-archive


# use custom pi image
export GONDOLIN_DEFAULT_IMAGE=pi-dev:latest

SCRIPTS="$HOME/.local/bin"
DOTFILES="$HOME/.dotfiles"
LLMS="$XDG_DATA_HOME/llms"

# FZF
export FZF_DEFAULT_OPTS_FILE="$DOTFILES/fzf-default-opts"
export FZF_DEFAULT_COMMAND='fd -H --ignore-file $DOTFILES/fd-ignore .'

export GRIM_DEFAULT_DIR="$XDG_SCREENSHOTS_DIR"

export SUDO_ASKPASS="$SCRIPTS/rofi-askpass"

export CALIBRE_USE_DARK_PALETTE=1
export DIFFPROG="nvim -d"

# export GTK_THEME='Gruvbox-Dark'
# export GTK2_RC_FILES=$XDG_DATA_HOME/themes/Gruvbox-Dark/gtk-2.0/gtkrc
# export QT_STYLE_OVERRIDE=Adwaita-Dark

# Fixing Paths
export LLAMA_CACHE="$XDG_DATA_HOME/llms"
export PI_CODING_AGENT_DIR="$XDG_CONFIG_HOME/pi"
export DOCKER_CONFIG="$XDG_CONFIG_HOME"/docker
export STACK_ROOT="$XDG_DATA_HOME"/stack
export MBSYNCRC="$XDG_CONFIG_HOME/mbsyncrc"
export CONAN_USER_HOME="$XDG_CONFIG_HOME/conan/"
export TASKRC="$XDG_CONFIG_HOME/task/taskrc"
export SQLITE_HISTORY=$XDG_DATA_HOME/sqlite_history
export SSB_HOME="$XDG_DATA_HOME/zoom"
export GRADLE_USER_HOME="$XDG_DATA_HOME"/gradle
# Android tools (including Java-based SDK/Gradle tools) share xdg-launch state.
export ANDROID_USER_HOME="${HOME%/.local/xdg-launch}/.local/xdg-launch/.android"
export GNUPGHOME="$XDG_DATA_HOME/gnupg"
export RUSTUP_HOME="$XDG_DATA_HOME"/rustup
export RANDFILE='$XDG_RUNTIME_DIR/rnd'
export CCACHE_CONFIGPATH="$XDG_CONFIG_HOME"/ccache.config
export CCACHE_DIR="$XDG_CACHE_HOME"/ccache
export NODE_REPL_HISTORY="$XDG_DATA_HOME"/node_repl_history
export NVM_DIR="$XDG_DATA_HOME"/nvm
export MPLAYER_HOME="$XDG_CONFIG_HOME"/mplayer
export NPM_CONFIG_USERCONFIG="$XDG_CONFIG_HOME/npm/npmrc"
export NOTMUCH_CONFIG="$XDG_CONFIG_HOME/notmuch/config"
export WINEPREFIX="$XDG_DATA_HOME"/wineprefixes/default
export PASSWORD_STORE_DIR="$XDG_DATA_HOME/password-store"
export OPAMROOT="$XDG_DATA_HOME/opam"
export _JAVA_OPTIONS=-Djava.util.prefs.userRoot="$XDG_CONFIG_HOME"/java
#export WGETRC="$XDG_CONFIG_HOME/wgetrc"
export GOPATH="$XDG_DATA_HOME"/go
export GTK2_RC_FILES="$XDG_CONFIG_HOME"/gtk-2.0/gtkrc
export VSCODE_PORTABLE="$XDG_DATA_HOME"/vscode
export CARGO_HOME="$XDG_DATA_HOME"/cargo
export NLTK_DATA="$XDG_DATA_HOME"/nltk

# Default Apps
export EDITOR="nvim"
export VISUAL="nvim"
export READER="zathura"
export BROWSER="gtk-launch zen"
export TERMINAL="kitty -1"
export VIDEO="mpv"
export IMAGE="imv"
export COLORTERM="truecolor"
export OPENER="xdg-open"
export PAGER="less --quit-if-one-screen --ignore-case --raw-control-chars --chop-long-lines"


export ZDOTDIR="$HOME/.config/zsh" 

# Configure zsh_autosuggestions
ZSH_AUTOSUGGEST_STRATEGY=(history completion)
ZSH_AUTOSUGGEST_HISTORY_IGNORE="newsboat|pipe-viewer"


# export MANWIDTH=60 # resizing window will work! nvim handles wrap
export MANWIDTH=999
export MANPAGER='nvim +Man!'
# Colored man pages
# export MANPAGER="sh -c 'col -bx | bat -l man -p'"
# export MANROFFOPT="-c" # Fix formatting errors

# Get LF icons to work
export LC_ALL="en_US.UTF-8"

# SWAY WAYLAND STUFF
export SDL_VIDEODRIVER=wayland
export _JAVA_AWT_WM_NOREPARENTING=1
export XDG_CURRENT_DESKTOP=sway
export XDG_SESSION_DESKTOP=sway
export GDK_BACKEND="wayland,x11"
export MOZ_ENABLE_WAYLAND=1

# source ~/.config/zsh/.secret.env # I moved this to $ZDOTDIR/scripts

# https://github.com/romkatv/powerlevel10k/issues/1591

# TODO debug OSC133 not working. [[ and ]] in :term is broken
# typeset -g POWERLEVEL9K_TERM_SHELL_INTEGRATION=true
