-- n shows the description and comments in a window, which is the Rust program in this folder.
local program = mp.get_script_directory() .. "/target/release/yt-info"

local function url()
    local path = mp.get_property("path", "")
    if path:match("^https?://") then return path end
    -- yt-dlp saves the address of a download in its comment tag.
    for tag, value in pairs(mp.get_property_native("metadata") or {}) do
        if tag:lower() == "comment" then
            for link in value:gmatch('https?://[^%s"<>]+') do
                local host = link:match("^https?://([^/]+)/")
                if host == "youtu.be" or host == "youtube.com" or (host and host:match("%.youtube%.com$")) then
                    return link
                end
            end
        end
    end
end

mp.add_key_binding("n", "youtube-info", function()
    if not mp.get_property("path") then return mp.osd_message("No video loaded") end
    local link = url()
    if not link then return mp.osd_message("No YouTube URL in this file's metadata") end
    local result = mp.command_native({
        name = "subprocess",
        playback_only = false,
        detach = true,
        args = {program, link},
    })
    if not result or result.status ~= 0 then mp.osd_message("Could not run yt-info. Run cargo build --release in scripts/youtube") end
end)
