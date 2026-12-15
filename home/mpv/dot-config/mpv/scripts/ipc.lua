-- One IPC socket per process, addressable by pid (used by `sm`).
mp.set_property("input-ipc-server", os.getenv("XDG_RUNTIME_DIR") .. "/mpv-" .. mp.get_property("pid"))
mp.register_event("shutdown", function() os.remove(mp.get_property("input-ipc-server")) end)
