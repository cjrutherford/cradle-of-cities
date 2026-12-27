# Browser releases

[Play Cradle of Cities](https://cjrutherford.github.io/cradle-of-cities/). Select **Play in browser** to download the game. It requires WebGL 2. Saves belong to the current browser profile and site. Clearing site data removes them.

## Publish a tested build

Use Linux with Rust, the `wasm32-unknown-unknown` target, wasm-pack, Python 3 and ImageMagick with WebP support (the `convert` command). Start from the source commit you want to release.

1. Run `tools/build-web.sh`. It creates the game in `dist/web`, including the illustration, dependency licences and download size. The web archive for Studio exports is a separate template.
2. Run `python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web`. Visit `http://127.0.0.1:8080/`, press Play and start a city. Check sound and input. Stop the server when done.
3. Run `tools/publish-pages.sh` with write access to the origin repository. It pushes the tested files to the root of `gh-pages`. Source changes alone do not deploy the game.
4. Check the Pages deployment in GitHub Actions and open the public link. The Pages source should remain the root of the `gh-pages` branch.

To roll back, rebuild the previous source revision and publish the resulting files. The publish script preserves branch history.


## Keeping the browser build small

The game release enables `compact-web`. Its build script writes WebP images
under Cargo's build directory. Terrain and sprite sheets use lossless encoding.
Story paintings and portraits use quality 90. Native builds, Studio files,
player packages and the source PNGs retain their original formats. The
release does not transcode speech, music or sound effects.

The web build reports the raw and gzip sizes. Compare both against the prior
release. GitHub checks the uncompressed file size and the publisher stops at
100 MiB. The gzip figure estimates the transfer on hosts with compression.
Always check the opening illustration and enter a town after an encoder change.
