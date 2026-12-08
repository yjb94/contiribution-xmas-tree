### Merry christmas

Turn your github contribution to a chrismas tree 🎄

<img width="446" alt="Screenshot 2024-12-20 at 12 44 41 AM" src="https://github.com/user-attachments/assets/a30352f3-4efb-4f1a-bc9f-b27c5c6236a1" />

https://github.com/user-attachments/assets/20581cb6-849a-49cc-97f6-b228b6d28ff5

### Development

Built with [Exact](https://github.com/expo/exact). Clone Exact next to this repository (`../exact`), install Bun 1.4.2 or later and rustup, then:

```sh
bun exact.mjs --help
bun .exact/checkout/scripts/exact.mjs setup --platform web
echo "GITHUB_TOKEN=<a GitHub token>" > .env.local
bun exact.mjs web          # http://127.0.0.1:8765/
bun exact.mjs verify web   # tests and checks
```
