local overlay = mp.create_osd_overlay('ass-events')
local keys = {}

local function dismiss()
    overlay:remove()
    for _, key in ipairs(keys) do mp.remove_key_binding(key) end
    keys = {}
end

local function bind(key, action)
    mp.add_forced_key_binding(key, key, action)
    keys[#keys + 1] = key
end

local function find_entry(id)
    for i, entry in ipairs(mp.get_property_native('playlist')) do
        if entry.id == id then return i - 1, entry.filename end
    end
end

mp.register_event('start-file', dismiss)
mp.register_event('end-file', function(event)
    if event.reason ~= 'error' then return end

    -- The current path may be gone, but the playlist retains the original URL.
    local id = event.playlist_entry_id
    local _, path = find_entry(id)
    if not path then return end

    bind('r', function()
        local index = find_entry(id)
        if not index then return dismiss() end
        mp.commandv('playlist-play-index', index)
    end)
    bind('c', function() mp.commandv('run', 'wl-copy', path) end)
    bind('q', function() mp.commandv('quit') end)
    bind('ESC', dismiss)

    local actions = '[r] Retry    [c] Copy path    [q] Quit'
    if path:match('^https?://') then
        actions = '[r] Retry    [b] Open in browser    [c] Copy URL    [q] Quit'
        bind('b', function() mp.commandv('run', 'xdg-open', path) end)
    end
    overlay.res_y = 720
    overlay.data = '{\\an8\\fs36}Failed to load video\\N{\\fs24}' .. actions
    overlay:update()
end)
