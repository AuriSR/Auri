# What commands write over and over, slowly enough to be heard: the scenario of
# progress in terminals writes these with "p bar" and the like, and that of
# what a terminal does not say with "p long"; "p table" writes a header and
# then more rows than the terminal has.
p() {
  case "$1" in
    bar) for n in 10 30 50 70 90 100; do f=$((n / 5)); printf '\rfile.iso %3d%%[%-20s] 3.1MB/s' "$n" "$(printf '%*s' "$f" '' | tr ' ' '=')"; sleep 0.4; done; printf '\nsaved\n' ;;
    build) for n in 1 2 3 4; do printf '\r\033[K   Compiling part%s\n    Building [%-10s] %s/4: part%s' "$n" "$(printf '%*s' $((n * 10 / 4)) '' | tr ' ' '=')" "$n" "$n"; sleep 0.5; done; printf '\r\033[K    Finished\n' ;;
    mark) for w in index packages; do for m in ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧; do printf '\r\033[K%s Fetching %s' "$m" "$w"; sleep 0.25; done; done; printf '\r\033[KFetched\n' ;;
    long) for n in 1 2 3 4 5 6 7 8 9 10 11 12; do echo "part $n"; sleep 0.5; done; echo 'all built' ;;
    ask) for n in 1 2 3 4 5 6 7 8; do echo "looking $n"; sleep 0.5; done; read -r -p 'Go on? [Y/n] ' a; echo "answer $a" ;;
    table) printf 'CITY       PEOPLE   REGION\ntown0      1000     north\n'; sleep 1; printf '%s\n' "$(for n in $(seq 1 90); do printf 'town%-4s   %-6s   north\n' "$n" "$((1000 + n))"; done)"; sleep 1 ;;
    clock) printf 'clock\n10:00 low\nend\n'; sleep 4; for n in 1 2 3; do printf '\033[2A\r10:0%s high\033[2B\r' "$n"; sleep 0.6; done; echo over ;;
  esac
}
