# Crimson Music
A YouTube Music player in Rust (Dioxus + RustyPipe) for Windows and Linux. Unofficial: it may
stop working when YouTube changes, and using it may break YouTube's terms.

## Build on GitHub
Upload these files to your repo (keep the `.github` folder). Open **Actions**, wait for **Build**,
then download `crimson-music-Windows` or `crimson-music-Linux` from the run page.

## Sign in
1. Open a private browser window and sign in at music.youtube.com.
2. Press F12, open **Network**, reload, click a request to `music.youtube.com`.
3. Under **Request headers**, copy the whole value of `cookie`.
4. Close the private window without signing out, then paste the value into the app.

The cookie gives access to your account. It is saved on your PC in the app's config folder.
Never commit it or send it to anyone.

## Discord
Create an application at discord.com/developers/applications (its name is what Discord shows),
copy the Application ID into Settings, and switch on "Show on Discord".

## Linux
Needs WebKitGTK 4.1, libxdo and GStreamer plugins (Ubuntu: `libwebkit2gtk-4.1-0 libxdo3
gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav`). Run `chmod +x` on the
downloaded files. If the window is blank, start with `WEBKIT_DISABLE_COMPOSITING_MODE=1`.
If it feels slow, set Blur to 0.

## If songs won't play
Keep `rustypipe-botguard` next to the app.
