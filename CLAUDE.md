# CLAUDE.md

이 파일은 Claude Code(claude.ai/code)가 이 레포의 코드를 다룰 때 참고하는 안내서다.

## 이 프로젝트는

GitHub 사용자의 최근 1년 contribution을 눈 내리는 픽셀 아트 크리스마스 트리로 바꿔 주는 앱이다. Expo의 Exact 프레임워크(https://github.com/expo/exact)로 작성했다. React와 React Native는 쓰지 않는다. 지금 빌드하고 검증하는 호스트는 웹뿐이다.

Exact는 pre-1.0이고 패키지 릴리스가 없다. 앱은 로컬 Exact 체크아웃을 `.exact/checkout` 링크로 참조해 빌드한다. `exact.mjs`는 그 체크아웃을 `../exact`에서 찾는다. 이 앱을 마지막으로 검증한 Exact 커밋은 `b7550d0857089282110e072f03e059d717e88ce7`이다. `AGENTS.md`는 Exact가 생성한 파일이고 `bun exact.mjs update`가 다시 쓴다.

Contract 문법은 최신 문서를 먼저 찾아본다. `.exact/checkout/docs/start-here.md`가 유일한 필독 문서이고, 이름 하나는 `bun exact.mjs contract vocab <name>`으로 찾는다.

## 명령

Bun 1.4.2 이상과 rustup이 PATH에 있어야 한다.

```sh
export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"

bun exact.mjs --help                 # 처음 한 번: .exact/checkout 링크를 만든다
bun .exact/checkout/scripts/exact.mjs setup --platform web   # 체크아웃에 맞는 툴체인 설치
bun exact.mjs web                    # dev 서버 http://127.0.0.1:8765/, 저장하면 다시 빌드
bun exact.mjs test web               # app.test.contract 전체
bun exact.mjs test web --only "<테스트 이름>"   # 테스트 하나(플래그는 test --help로 확인)
bun exact.mjs verify web             # 빌드, 테스트, 라이트/다크, 두 화면 크기, 접근성 검사
bun exact.mjs contract build app.contract --json --errors-only   # 컴파일 게이트, []면 통과
bun exact.mjs web-build --out dist   # 정적 사이트 산출물
bun exact.mjs agent web "<op>" ...   # 화면을 직접 구동(tree, tap, type, state, clock, screenshot)
cargo fmt --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu   # gpu/ 포맷, verify가 unformatted라고 하면
.claude/skills/verify-xmas-tree/scripts/scene-live.sh   # 진짜 Chrome에서 3D 장면과 평면 전환을 판정
```

동작을 바꾼 뒤에는 `verify-xmas-tree` 스킬로 검증한다.

## 설정

`app.json`의 `env`에 선언된 값은 빌드 때 `app.ts`에 인라인된다. 환경 변수, `.env.local`, `.env` 순으로 읽는다. 모든 값이 클라이언트에 실려 나간다.

- `GITHUB_TOKEN`: GitHub GraphQL API의 Bearer 토큰. 없으면 모든 조회가 실패한다.
- `SITE_URL`: 네이티브 호스트에서 공유 링크의 앞부분. 기본값은 `http://127.0.0.1:8765`다. 웹에서는 쓰이지 않는다. 웹은 `modules/web/index.js`가 답하는 페이지의 실제 origin을 쓴다.

## 아키텍처

앱은 아래 파일들이 전부다.

- `app.contract`: 화면. 라우트는 `home "/"`와 그 아래 `tree "/tree"` 둘이다. 트리 화면의 사용자는 쿼리 `?userName=`에서 읽는다.
- `app.ts`: 데이터 모듈. Contract가 부르는 source 세 개(`loadHome`, `loadTree`, `findUser`)에 답한다. GitHub 호출, 트리 격자 계산, 눈송이 생성이 모두 여기 있다.
- `constants.ts`: 홈 화면 글자의 좌표와 트리 비율표(`TREE_BREAKPOINTS`).
- `modules/web/index.js`: 웹 페이지 모듈. 데이터 모듈은 페이지를 볼 수 없어서, `loadTree`가 `native.later`로 여기에 페이지의 origin을 묻는다.
- `app.test.contract`: 테스트. 파일 첫 줄의 `answer fetch`가 GitHub 응답을 가짜로 넣는다.
- `gpu/`: 트리를 3D 블록으로 그리는 GPU 모듈(Rust, wgpu). `src/lib.rs`가 surface `tree_scene`을 등록하고, `src/tree_scene.rs`가 블록을 만들고 카메라를 움직이며, `src/tree_scene.wgsl`이 블록과 밤하늘을 그린다. Exact가 `.exact/gpu/`에 workspace를 만들어 빌드한다. 웹 빌드는 이 crate를 `dist/gpu_bg.wasm`으로 낸다. 루트의 `rust-toolchain.toml`과 `.cargo/config.toml`은 Exact가 생성하고 gitignore돼 있다. 이 crate는 Exact의 lock에 더하는 의존성이 없어서 `Cargo.gpu.lock`이 없다.

데이터 흐름:

1. 홈에서 제출하면 `findUser` mutation이 GitHub를 조회한다. 성공하면 `afterFind`가 `/tree?userName=<name>`을 push하고, 실패하면 홈에 머문다.
2. 트리 화면의 `tree` resource가 `loadTree(userName)`을 부른다. `app.ts`는 사용자명별 조회 Promise를 `fetched` Map에 기억하므로 1의 응답을 다시 쓴다. 딥링크로 열면 여기서 처음 조회한다.
3. `drawTree`가 55 x 40 격자를 색 문자열로 채운다. contribution이 있는 날만 잎이 되고, 색은 contribution 사분위를 따른다. 별과 장식은 같은 격자에 덮어쓴다.
4. 같은 격자가 두 번 나간다. `tree.rows`는 `Pixels`가 그리는 상자 격자이고, `tree.scene`은 GPU surface가 읽는 문자열이다. `scene`은 행마다 칸을 `rrggbb`로(밤하늘은 `......`) 잇고 행을 줄바꿈으로 잇는다. 밤하늘 색은 `tree.sky`로 따로 간다.

Exact의 데이터 모듈은 시계와 난수를 직접 읽을 수 없다. 그래서 `exactTime()`의 `seed`와 `epochAtZero`를 resource의 `with` 절로 넘기고, `app.ts`의 `generator(seed)`가 트리 가장자리, 장식 위치, 눈송이를 만든다. seed는 실행마다 새로 나온다.

트리 화면의 `grid` 안에는 상자 격자가 늘 있고, 그 위를 `canvas surface=tree_scene(tree.scene, tree.sky, flat)`이 덮는다. 시점은 Contract 상태 `flat`이 정한다. 캔버스를 탭하면 `flip`이 `flat`을 뒤집고, surface는 `bind`로 새 값을 받아 진행도를 목표로 부드럽게 쫓는다. 움직임이 끝나면 `render`가 `false`를 돌려 프레임을 더 그리지 않는다. Reduce Motion이면 바로 끝낸다. 평면 시점은 깊이를 0으로 접고 정면에서 보므로 블록마다 자기 칸에 자기 색으로 놓인다. 3D 시점은 행마다 줄기 열을 축으로 돌려 만든 부피다. 새 트리는 `afterFind`가 `flat`을 `false`로 돌려 3D로 시작한다.

WebGPU가 없거나 surface가 첫 프레임 전에 실패하면 캔버스가 보이지 않고 아래의 상자 격자가 그대로 보인다. 그때 캔버스가 탭을 가로채지 않도록 `exactSurface("tree_scene")`의 `presented`가 참이 될 때까지 캔버스를 `inert`로 둔다. 같은 레코드의 `blocks`는 장면의 블록 수다.

눈은 캔버스가 아니라 상자다. `Snow` 컴포넌트가 눈송이마다 격자 높이만큼 긴 투명 기둥을 두고, 그 바닥에 붙은 흰 상자를 `fall` keyframes로 위에서 내린다. 홈에서는 `infinite`로 반복하고, 트리에서는 한 번 내려 바닥에 쌓인다.

픽셀 아트 색은 다크 모드에서도 바뀌지 않아야 하므로 해당 줄 위에 `// exact-accept lower-colour-one-scheme` 주석으로 컴파일러 경고를 받아들였다. 그 밖의 배경과 글자색은 플랫폼에 맡긴다.

## 규칙

- 유저에게는 한국어로만 답한다.
