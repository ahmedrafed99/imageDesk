#!/usr/bin/env bash
# Converts the icon to every output format, then reads every result back.
# Run from the repo root:  bash tools/check-formats.sh
set -u
cargo build --release --bin imagedesk-cli || exit 1
cli=target/release/imagedesk-cli.exe
out=.claude/tmp/format-check
failed=0

$cli convert assets/icon.svg --to png --out $out --force || failed=1
for format in jpg webp gif bmp tiff ico avif tga qoi ppm hdr exr ff; do
    $cli convert $out/icon.png --to $format --out $out --force || failed=1
done
for mode in auto line-art color embed; do
    $cli convert $out/icon.png --to svg --svg $mode --out $out/$mode --force || failed=1
    $cli convert $out/$mode/icon.svg --to png --out $out/$mode --force || failed=1
done
for file in $out/icon.*; do
    case $file in
        *.avif) continue ;; # write-only
    esac
    name=${file##*.}
    $cli convert "$file" --to png --out $out/back/$name --force >/dev/null || failed=1
done
ls -l $out
[ $failed -eq 0 ] && echo "ALL FORMATS OK" || echo "SOME CONVERSIONS FAILED"
exit $failed
