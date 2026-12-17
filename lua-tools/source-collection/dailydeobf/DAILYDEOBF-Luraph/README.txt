DAILY DEOBF - Luraph deobfuscators
===================================

luraph-v14.7-engine/   Luraph 14.7, 14.8 and 14.9 (and 14.3 through it)
    python3 cli.py input.lua -o out.luau --engine 14.7      (or 14.8 / 14.9)
    14.3: same, with --engine 14.7 and DEVIRT_LIFT_UNRUN=1 set
    Settings the Discord bot uses:
      DEVIRT_ALLOW_PARTIAL=1 python3 cli.py input.lua -o out.luau --engine 14.7 \
        --strings --trace-fallback --keep-work --max-runs 16 --devirt-rounds 200 \
        --budget 60 --timeout 180

luraph-v14.3-engine/   Luraph 14.3 static analysis (payload decode + report)
    python3 daily_cli.py ...

luraph-v15.1-engine/   Luraph 15, 15.1 and 15.2
    node deob.js input.lua -o out.lua --plugin luraph_v15

luraph-v15-engine/     older Luraph 15 engine; also holds the shared luau and
                       luau-ast binaries the 14.x engine uses (bin/)

Needs: Python 3, Node.js (15.x engine). Keep the folders side by side.
