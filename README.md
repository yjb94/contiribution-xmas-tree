### Merry christmas

Turn your github contribution to a chrismas tree 🎄

<img width="280" alt="The whole flow: the title rises, a name is sent, the year's calendar becomes the tree, and the toggle turns it flat and back" src="docs/readme/demo.gif" />

| Home | Tree | Tree in 2D |
| --- | --- | --- |
| <img width="240" alt="The home: the title as a tree for each letter under falling snow, above the name field" src="docs/readme/home.png" /> | <img width="240" alt="A year of contributions as a 3D tree with ornaments, lights and a star on a snowy block of ground" src="docs/readme/tree.png" /> | <img width="240" alt="The same tree turned flat, a cell for each day" src="docs/readme/tree-2d.png" /> |

### Development

Built with [Exact](https://github.com/expo/exact). Clone Exact next to this repository (`../exact`), install Bun 1.4.2 or later and rustup, then:

```sh
bun exact.mjs --help
bun .exact/checkout/scripts/exact.mjs setup --platform web
echo "GITHUB_TOKEN=<a GitHub token>" > .env.local
bun exact.mjs web          # http://127.0.0.1:8765/
bun exact.mjs verify web   # tests and checks
```

### Deployment

Netlify builds the site on every push. `netlify.toml` sets the build command to `bash netlify/build.sh`, which overrides any command saved in Netlify's UI. The script needs only bash, git, curl and a C compiler. It installs Bun and rustup when they are missing, fetches the Exact commit that `exact.mjs` records, runs Exact's web setup, and builds the site into `dist/`.

The site's Netlify environment variables need `GITHUB_TOKEN`; the older name `EXPO_PUBLIC_GITHUB_API_KEY` also works. The token is inlined into the page, so the build stops when neither is set.

The same command builds the site on any clean machine:

```sh
GITHUB_TOKEN=<a GitHub token> bash netlify/build.sh
```

It clones Exact into `~/.cache/exact-checkout/<commit>`. `EXACT=../exact` reuses a checkout instead, if that checkout is at the recorded commit.
