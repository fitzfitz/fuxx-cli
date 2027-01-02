# fuxx shell integration (zsh 5.1 or later). fuxx writes this file at startup; edits are
# replaced. Sourced by fuxx's .zshenv in an interactive shell.
#
# Marks each command with the OSC 133 marks fuxx's command blocks read:
#   A  prompt starts   (at the start of PS1)
#   B  prompt ends     (at the end of PS1)
#   C  output starts   (preexec), with the command line percent-encoded as cmdline_url
#   D  command done    (first in precmd, only after a command ran), with its exit status
# and says the folder the shell is in (OSC 7), at each prompt and each `cd`.

# Sourced again (a .zshrc that sources it): everything is in place already.
(( ${+_fuxx_running} )) && 'builtin' 'return' 0

# 1 from a command's start (preexec) until its D is sent.
'builtin' 'typeset' -gi _fuxx_running=0
# 1 once the line-init hook is added (at the first prompt, when the line editor is on).
'builtin' 'typeset' -gi _fuxx_hooked=0
# 1 once powerlevel10k is unloaded for the chat view's own prompt (_fuxx_own_prompt).
'builtin' 'typeset' -gi _fuxx_unloaded=0
# Where the marks go: the terminal itself, so a redirected or closed stdout (`exec >file`)
# neither gets them nor loses them. Stdout if /dev/tty can't be opened. Not passed on to
# programs the shell runs (cloexec).
'builtin' 'typeset' -gi _fuxx_fd=1
{ 'builtin' 'zmodload' zsh/system && 'builtin' 'sysopen' -wu _fuxx_fd -o cloexec /dev/tty } 2>/dev/null ||
    _fuxx_fd=1

# $1 percent-encoded, in REPLY, byte by byte: everything but A-Z a-z 0-9 . _ ~ / - becomes %XX,
# so a mark holds printable ASCII only, and never a `;`. The caller sets extendedglob and
# multibyte off.
_fuxx_encode() {
    REPLY="${1//(#m)[^A-Za-z0-9._~\/-]/%${(l:2::0:)$(([##16]#MATCH))}}"
}

# OSC 7: the folder the shell is in, so fuxx shows it (the background service's shells have no
# process id in the app). It names no host, which is this Mac. After a program that said another
# folder (a shell over ssh) the next prompt says this one again. Not in a subshell, whose `cd`
# is not the shell's.
_fuxx_say_folder() {
    (( ! ZSH_SUBSHELL )) || return 0
    'builtin' 'emulate' -L zsh -o extendedglob +o multibyte
    local REPLY
    _fuxx_encode "$PWD"
    builtin print -rnu $_fuxx_fd -- $'\e]7;file://'"$REPLY"$'\a'
}

# C, with the command line as typed ($1). Sent without it when there is none or it is over
# 2,048 bytes of UTF-8.
# Not for an `exec` that replaces the shell (`exec zsh`, also after `NAME=value` assignments,
# `builtin` or `command`; not `exec >file`, which only redirects): the new shell never sends D,
# nor marks at all.
_fuxx_preexec() {
    'builtin' 'emulate' -L zsh -o extendedglob +o multibyte
    if [[ $1 == *exec* ]]; then
        local -a w=(${(z)1})
        while [[ $w[1] == [A-Za-z_][A-Za-z0-9_]#=* ]]; do 'builtin' 'shift' w; done
        while [[ $w[1] == (builtin|command) ]]; do 'builtin' 'shift' w; done
        [[ $w[1] == exec && -n $w[2] && $w[2] != ([0-9]#(\<|\>|\&\>)*|\{*\}) ]] && return 0
    fi
    _fuxx_running=1
    if (( ${#1} == 0 || ${#1} > 2048 )); then
        builtin print -rnu $_fuxx_fd -- $'\e]133;C\a'
    else
        local REPLY
        _fuxx_encode "$1"
        builtin print -rnu $_fuxx_fd -- $'\e]133;C;cmdline_url='"$REPLY"$'\a'
    fi
}

# Makes sure PS1 starts with A and ends with B, once each: adds what a prompt theme dropped,
# and drops copies a theme kept inside it (pure keeps what follows its prompt's last newline,
# and with it an A this hook had put there).
_fuxx_mark_prompt() {
    'builtin' 'emulate' -L zsh -o extendedglob
    local a=$'%{\e]133;A\a%}' b=$'%{\e]133;B\a%}'
    [[ $PS1 == "$a"* && ${PS1#"$a"} != *"$a"* ]] || PS1="$a${PS1//"$a"/}"
    if [[ $PS1 != *"$b" || ${PS1%"$b"} == *"$b"* ]]; then
        PS1=${PS1//"$b"/}
        # A lone % at the end would read the mark's %{ as %%{, a literal %.
        (( ${#${(M)PS1%%%#}} % 2 )) && PS1+='%'
        PS1+="$b"
    fi
}

# The chat view's prompt (_fuxx_cards, set by fuxx's .zshenv from FUXX_ZSH_CARDS): `❯ `, the two
# columns the composer keeps for its own ❯, and no right prompt; the composer shows the folder and
# branch itself. powerlevel10k is unloaded first, once, with its own unload function (the zsh
# plugin standard), but not while its instant prompt is up: its own first-prompt hook runs after
# fuxx's and finishes it, and unloaded before that it deletes the instant prompt it saved (your
# other terminals' too). The line-init hook unloads it then. Only this shell: your files and other
# terminals keep your theme.
_fuxx_own_prompt() {
    if (( $+functions[powerlevel10k_plugin_unload] && ! _fuxx_unloaded &&
        ! ${+__p9k_instant_prompt_active} )); then
        _fuxx_unloaded=1
        powerlevel10k_plugin_unload
    fi
    # %G: one column, also in the C locale (fuxx.app opened from the Finder has no LANG), where
    # zsh would count the glyph's three bytes.
    PS1='%{❯%G%} ' RPROMPT='' RPS1=''
}

# D with the status, when a command ran. First in precmd_functions, so what the other hooks
# print (a timing plugin's line) is not the command's output. $? is read before anything.
_fuxx_done() {
    local ret=$?
    'builtin' 'emulate' -L zsh
    (( _fuxx_running )) || return 0
    _fuxx_running=0
    builtin print -rnu $_fuxx_fd -- $'\e]133;D;'"$ret"$'\a'
}

# _fuxx_done first in precmd_functions and, unless $1 is `first`, _fuxx_precmd last, whatever
# moved them.
_fuxx_order() {
    'builtin' 'emulate' -L zsh
    [[ ${precmd_functions[1]} == _fuxx_done ]] ||
        precmd_functions=(_fuxx_done ${precmd_functions:#_fuxx_done})
    [[ $1 == first || ${precmd_functions[-1]} == _fuxx_precmd ]] ||
        precmd_functions=(${precmd_functions:#_fuxx_precmd} _fuxx_precmd)
}

# The prompt's marks. It moves itself after the other precmd hooks, so a theme's rebuilt PS1 is
# marked; for a theme that moves its own hook last at every prompt too (powerlevel10k), the
# line-init hook below moves it back once the prompt is up.
_fuxx_precmd() {
    local percent=${options[promptpercent]} zle_on=${options[zle]}
    'builtin' 'emulate' -L zsh
    _fuxx_say_folder
    # powerlevel10k builds PS1 again where no hook can mark it (its transient prompt, Ctrl-C,
    # instant prompt): have it put A and B in every prompt it builds, as it does for kitty and
    # Warp. Not if you set this yourself. It reads it at its first prompt, after this hook.
    # Not in the chat view, where it is unloaded (_fuxx_own_prompt).
    (( ${_fuxx_cards:-0} || ! $+functions[p10k] || $+POWERLEVEL9K_TERM_SHELL_INTEGRATION )) ||
        'builtin' 'typeset' -g POWERLEVEL9K_TERM_SHELL_INTEGRATION=true
    (( ! ${_fuxx_cards:-0} )) || _fuxx_own_prompt
    # Without prompt_percent, %{ %} would show as text.
    [[ $percent == on ]] || return 0
    if (( ${_fuxx_cards:-0} )); then
        _fuxx_mark_prompt
    else
        _fuxx_p10k_marks || _fuxx_mark_prompt
    fi
    _fuxx_order
    if (( ! _fuxx_hooked )) && [[ $zle_on == on ]]; then
        _fuxx_hooked=1
        # zsh 5.3 or later; without it, no line-init hook. +X loads it now, and fails if it
        # can't be found, or if something loaded it already (then it is no autoload stub).
        if builtin autoload -Uz +X add-zle-hook-widget 2>/dev/null ||
            [[ ${functions[add-zle-hook-widget]-builtin autoload -X} != 'builtin autoload -X'* ]]
        then
            add-zle-hook-widget line-init _fuxx_line_init
        fi
    fi
}

# Whether powerlevel10k puts A and B in its prompts itself. Its own C and D are then turned
# off: it sends them for an empty line too, so Return or Ctrl-C at a prompt would be a block.
_fuxx_p10k_marks() {
    (( ${_POWERLEVEL9K_TERM_SHELL_INTEGRATION:-0} )) || return 1
    (( ! $+_p9k__iterm_cmd )) || unset _p9k__iterm_cmd
}

# At every prompt, once it is up: put _fuxx_done first again and _fuxx_precmd last (a theme's
# hook may have moved itself before or after them), and if a hook that ran after it built PS1
# again, mark it and redraw. No emulate here: the prompt is drawn again with your options
# (prompt_subst and all).
_fuxx_line_init() {
    if (( ! ${_fuxx_cards:-0} )) && _fuxx_p10k_marks; then
        _fuxx_order first
        return 0
    fi
    _fuxx_order
    # (`-`: your nounset, with no right prompt set.)
    local before=$PS1$'\n'${RPROMPT-}$'\n'${RPS1-}
    # The chat view: fuxx's prompt again, if a hook that ran after it built yours.
    (( ! ${_fuxx_cards:-0} )) || _fuxx_own_prompt
    [[ ${options[promptpercent]} != on ]] || _fuxx_mark_prompt
    [[ $PS1$'\n'${RPROMPT-}$'\n'${RPS1-} == "$before" ]] || zle .reset-prompt
}

'builtin' 'typeset' -ga precmd_functions preexec_functions chpwd_functions
precmd_functions=(_fuxx_done $precmd_functions _fuxx_precmd)
preexec_functions+=(_fuxx_preexec)
chpwd_functions+=(_fuxx_say_folder)
