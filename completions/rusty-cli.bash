_rusty_cli() {
    local cur prev words cword
    _init_completion || return

    if [[ "$cur" == *"@path{"* && "$cur" != *"@path{"*"}"* ]]; then
        local path_prefix="${cur##*@path\{}"
        local pre="${cur%@path\{*}@path{"
        local files=()
        for f in $(compgen -f -- "$path_prefix"); do
            if [[ -d "$f" ]]; then
                files+=( "$f/" )
            else
                files+=( "$f}" )
            fi
        done
        COMPREPLY=( "${files[@]/#/$pre}" )
        return 0
    elif [[ "$cur" == *"@"* ]]; then
        local tag_prefix="${cur##*@}"
        local pre="${cur%@*}@"
        local tags=( $(compgen -W "path{ url{" -- "$tag_prefix") )
        COMPREPLY=( "${tags[@]/#/$pre}" )
        return 0
    fi

    case "$prev" in
        -c|--command)
            return 0
            ;;
        -q|--question)
            return 0
            ;;
        -m|--model)
            COMPREPLY=( $(compgen -W "qwen2.5-coder:7b dengcao/Qwen3-14B:Q5_K_M qwen2.5-coder:1.5b llama3.2" -- "$cur") )
            return 0
            ;;
        --completions)
            COMPREPLY=( $(compgen -W "bash zsh fish powershell elvish" -- "$cur") )
            return 0
            ;;
    esac

    COMPREPLY=( $(compgen -W "-c --command -q --question -d --detailed -x --execute -m --model --host --temperature -v --verbose -i --interactive --no-pager --completions --install-completions --install -h --help -V --version" -- "$cur") )
    return 0
}

complete -F _rusty_cli rusty-cli
