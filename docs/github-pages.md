# Browser releases

[Play Jank City Builder](https://cjrutherford.github.io/jank-city-builder/). Select **Play in browser** to download the game. It requires WebGL 2. Saves belong to the current browser profile and site. Clearing site data removes them.

## Publish a tested build

Use Linux with Rust, the `wasm32-unknown-unknown` target, wasm-pack and Python 3. Start from the source commit you want to release.

1. Run `tools/build-web.sh`. It creates the game in `dist/web`, including the illustration, dependency licences and download size. The web archive for Studio exports is a separate template.
2. Run `python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web`. Visit `http://127.0.0.1:8080/`, press Play and start a city. Check sound and input. Stop the server when done.
3. Run `tools/publish-pages.sh` with write access to the origin repository. It pushes the tested files to the root of `gh-pages`. Source changes alone do not deploy the game.
4. Check the Pages deployment in GitHub Actions and open the public link. The Pages source should remain the root of the `gh-pages` branch.

To roll back, rebuild the previous source revision and publish the resulting files. The publish script preserves branch history.
