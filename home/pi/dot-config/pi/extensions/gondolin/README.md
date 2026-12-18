# Pi development VM

Linux x86-64 host: install QEMU (including virtio-gpu and qemu-img), e2fsprogs,
util-linux, uv and Node. From this directory:

```sh
npm ci --ignore-scripts
npm run build
node ../../tests/gondolin-vm.mjs
```

Rebuild after changing the search dependencies, `build-config.json` or `nix.conf`. Restart Pi or `/reload`
to load extension changes. Pi's normal session/resume behavior is unchanged.

- `/vm off` runs standard tools directly on the host without approval. `/vm on`
  restores guest routing. Both preserve the running VM.
- `web_search(query, count?)` always runs in the guest. Search dependencies are
  installed at image build time, not on first use. Default 5 results, maximum 10.
- `/vm` shows the active guest and disk. `/vm shell` attaches; `exit` returns to Pi.
- `/vm reset` (agent: `vm_reset`) replaces the guest, keeping `/workspace`,
  `/nix` and `/cache`. `/vm clean` also discards **this slot's** caches after confirmation.
- `/workspace` writes through to the launch directory. Launch in the project,
  not your home directory. Pi config and runtime mounts are read-only.
- `/nix` and `/cache` share a sparse 32 GiB guest disk under
  `$XDG_CACHE_HOME/pi-gondolin` (default `~/.cache/pi-gondolin`). A canonical
  project path selects a pool; overlapping sessions use separate disks.
  Stop Pi before removing unused disks. The host Nix store is never mounted.

Use native tooling for fast iteration. For Nix projects, run `nix develop -c …`
and test `nix build` outputs. Build again from reviewed sources on the host;
don't import guest store contents. Host and guest share source, not trust.

The guest has an emulated display, not GPU passthrough. `modprobe virtio_gpu`
creates guest-local DRM devices. Provision the compositor, test services and
input tools as needed inside the VM. No host desktop connection is required.
