// Linux host: node tests/gondolin-vm.mjs. Requires the pi-dev:nix image.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { boot, reserveDisk } from '../extensions/gondolin/machine.ts';

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'pi-machine-'));
const project = path.join(root, 'project');
fs.mkdirSync(project);
const slot = reserveDisk(project);
const cache = path.dirname(slot.disk);
slot.release();

async function session(command) {
  const slot = reserveDisk(project);
  try {
    const other = reserveDisk(project);
    assert.notEqual(other.disk, slot.disk);
    other.release();
    const vm = await boot(project, slot.disk);
    try {
      const result = await vm.exec(['/bin/bash', '-lec', command]);
      assert.equal(result.exitCode, 0, result.stderr + result.stdout);
      return result.stdout.trim();
    } finally {
      await vm.close();
    }
  } finally {
    slot.release();
  }
}

try {
  const output = await session(`
    test "$XDG_CACHE_HOME" = /cache
    modprobe virtio_gpu
    test -c /dev/dri/card0
    touch /cache/warm /etc/guest-only
    mkdir /tmp/probe
    cd /tmp/probe
    cat > flake.nix <<'NIX'
    {
      outputs = { self }: {
        packages.x86_64-linux.default = derivation {
          name = "sandbox-probe";
          system = "x86_64-linux";
          builder = "/bin/sh";
          args = [ "-ec" "test ! -e /etc/guest-only; echo passed > $out" ];
        };
      };
    }
NIX
    nix build --offline --no-link --print-out-paths
    sync
  `);
  assert.match(output, /^\/nix\/store\/[a-z0-9]+-sandbox-probe$/);
  assert.equal(await session(`
    test ! -e /etc/guest-only
    test -f /cache/warm
    nix path-info --offline ${output} > /dev/null
    cat ${output}
  `), 'passed');
  console.log('PASS: sandboxed build, virtual display, exclusive slots, warm store and fresh root');
} finally {
  fs.rmSync(cache, { recursive: true });
  fs.rmSync(root, { recursive: true });
}
