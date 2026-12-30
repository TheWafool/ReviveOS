# System-wide settings for fish. Your own go in ~/.config/fish/config.fish.
set -l sw /run/current-system/sw

if status is-login; and not set -q REVIVE_ENV
    set -gx REVIVE_ENV 1
    set -gx PATH $HOME/.local/bin /run/wrappers/bin $sw/bin
    set -gx XDG_DATA_DIRS (string join : /run/current-system/desktop/{data,games,music,small}):$HOME/.local/share:$HOME/.local/share/flatpak/exports/share:/usr/local/share:$sw/share
    set -gx XDG_CONFIG_DIRS /etc/xdg:$sw/etc/xdg
    set -gx TERMINFO_DIRS $sw/share/terminfo
    set -gx SSL_CERT_FILE /etc/ssl/certs/ca-certificates.crt
    set -gx NIX_SSL_CERT_FILE /etc/ssl/certs/ca-certificates.crt
    set -q LANG; or set -gx LANG C.UTF-8
    set -q EDITOR; or set -gx EDITOR nano
    set -q PAGER; or set -gx PAGER less
    set -q LESS; or set -gx LESS -R
    umask 022
end

status is-interactive; or exit

# Suggestions for the arguments of installed programs.
set -a fish_complete_path $sw/share/fish/vendor_completions.d
set -a fish_function_path $sw/share/fish/vendor_functions.d

set -g fish_color_command cyan
set -g fish_color_param normal
set -g fish_color_quote yellow
set -g fish_color_error red
set -g fish_color_autosuggestion brblack
set -g fish_color_valid_path --underline

function fish_greeting
    if status is-login; and type -q fastfetch
        fastfetch --logo none --structure Title:OS:Kernel:Uptime:Packages:CPU:GPU:Memory:Disk
    end
end

function fish_prompt
    set -l failed $status
    set -q SSH_TTY; and echo -ns (set_color yellow) $USER@$hostname ' '
    echo -ns (set_color --bold cyan) (prompt_pwd) (set_color normal)
    type -q git; and echo -ns (set_color brblack) (fish_git_prompt) (set_color normal)
    test $failed -ne 0; and echo -ns (set_color red) " $failed"
    fish_is_root_user; and echo -ns (set_color red) ' # '; or echo -ns (set_color cyan) ' > '
    set_color normal
end

if type -q eza
    alias ls 'eza --group-directories-first'
    alias ll 'eza --group-directories-first --long --git'
    alias la 'eza --group-directories-first --long --all'
    alias tree 'eza --tree'
else
    alias ll 'ls -lh'
    alias la 'ls -lah'
end
type -q fzf; and fzf --fish | source
alias .. 'cd ..'
