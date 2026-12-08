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
bun test                             # tree.test.ts: 트리 알고리즘(tree.ts)의 성질, 1초 안에 끝난다
bun .claude/skills/verify-xmas-tree/scripts/tree-preview.ts   # 가짜 1년치 트리들을 브라우저 없이 PNG로(--help 대신 파일 머리 주석)
cargo fmt --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu   # gpu/ 포맷, verify가 unformatted라고 하면
cargo test --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu  # gpu/ 단위 테스트(장면 읽기, 조각, 등장 연출, 셰이더 검증)
.claude/skills/verify-xmas-tree/scripts/scene-live.sh   # 진짜 Chrome에서 등장 연출, 3D 장면, 평면 전환, 3D 눈을 판정
```

동작을 바꾼 뒤에는 `verify-xmas-tree` 스킬로 검증한다.

## 설정

`app.json`의 `env`에 선언된 값은 빌드 때 `app.ts`에 인라인된다. 환경 변수, `.env.local`, `.env` 순으로 읽는다. 모든 값이 클라이언트에 실려 나간다.

- `GITHUB_TOKEN`: GitHub GraphQL API의 Bearer 토큰. 없으면 모든 조회가 실패한다.
- `SITE_URL`: 네이티브 호스트에서 공유 링크의 앞부분. 기본값은 `http://127.0.0.1:8765`다. 웹에서는 쓰이지 않는다. 웹은 `modules/web/index.js`가 답하는 페이지의 실제 origin을 쓴다.

## 아키텍처

앱은 아래 파일들이 전부다.

- `app.contract`: 화면. 라우트는 `home "/"`와 그 아래 `tree "/tree"` 둘이다. 트리 화면의 사용자는 쿼리 `?userName=`에서 읽는다.
- `app.ts`: 데이터 모듈. Contract가 부르는 source 세 개(`loadHome`, `loadTree`, `findUser`)에 답한다. GitHub 호출, 눈송이 생성, 상자 격자 색과 GPU 장면 문자열 작성이 여기 있다. 밤하늘과 눈의 색은 여기에 있다.
- `tree.ts`: 트리 알고리즘. 순수 함수이고 무작위는 넘겨받은 `next`(`generator(seed)`)에서만 나온다. `plant(days, next)`가 잎, 오너먼트, 별, 줄기를 놓은 격자와 격자 크기, 날마다 그 날이 된 칸(`homes`)과 그 칸의 그늘 값(`shade`), 3D 칸마다 뒤에서 앞으로의 블록 색(`stacks`)을 돌려준다. 트리의 칸 색과 격자 비율은 여기에만 있다.
- `tree.test.ts`: `bun test`로 도는 `tree.ts`의 성질 테스트(잎 수, 3단 이상, 아래 단이 더 넓음, 떠 있는 칸과 구멍 없음, 줄기와 별의 자리, 오너먼트, 명암 정렬, 같은 seed면 같은 그림, green day 0일).
- `constants.ts`: 홈 화면 글자의 좌표.
- `modules/web/index.js`: 웹 페이지 모듈. 데이터 모듈은 페이지를 볼 수 없어서, `loadTree`가 `native.later`로 여기에 페이지의 origin을 묻는다.
- `app.test.contract`: 테스트. 파일 첫 줄의 `answer fetch`가 GitHub 응답을 가짜로 넣는다.
- `gpu/`: 트리 화면의 장면을 그리는 GPU 모듈(Rust, wgpu). Exact가 `.exact/gpu/`에 workspace를 만들어 빌드한다.
  - `src/lib.rs`: surface `tree_scene`을 등록한다.
  - `src/scene.rs`: `app.ts`가 쓴 장면 문자열을 한 번 읽어 칸(종류와 색), 칸마다 3D 블록 색(`stack`), 날(잔디 표 자리와 그 날이 된 칸), 눈송이로 바꾼다. 형식은 파일 머리 주석에 있다.
  - `src/world.rs`: 칸을 그 칸의 `stack`대로 3D 조각(블록, 오너먼트 공, 별)으로 쌓고, 조각마다 등장하는 방식과 눈송이의 낙하를 정한다.
  - `src/intro.rs`: 등장 연출의 단계와 시간표, 잔디 표의 배치.
  - `src/view.rs`: 3D 시점과 평면 시점의 카메라, 그 사이의 보간.
  - `src/tree_scene.rs`: surface 본체. 시계, 시점 전환, 레코드 발행, 렌더 패스.
  - `src/tree_scene.wgsl`: 블록, 공, 별, 밤하늘 셰이더. 웹 빌드는 이 crate를 `dist/gpu_bg.wasm`으로 낸다. 루트의 `rust-toolchain.toml`과 `.cargo/config.toml`은 Exact가 생성하고 gitignore돼 있다. 이 crate는 Exact의 lock에 더하는 의존성이 없어서 `Cargo.gpu.lock`이 없다.

데이터 흐름:

1. 홈에서 제출하면 `findUser` mutation이 GitHub를 조회한다. 성공하면 `afterFind`가 `/tree?userName=<name>`을 push하고, 실패하면 홈에 머문다.
2. 트리 화면의 `tree` resource가 `loadTree(userName)`을 부른다. `app.ts`는 사용자명별 조회 Promise를 `fetched` Map에 기억하므로 1의 응답을 다시 쓴다. 딥링크로 열면 여기서 처음 조회한다.
3. `tree.ts`의 `plant`가 트리를 짓는다. contribution이 있는 날 하나가 잎 하나다.
   - 모양: 크라운은 잎과 오너먼트 수만큼의 칸으로 된 3~5단 전나무다. 단 수는 트리 높이로 정한다. 각 단은 아래로 넓어지는 원뿔이고 마지막 행에서 가장 넓다. 큰 트리에서는 그 끝이 아래로 처진다. 다음 단은 그 아래 행에서 안쪽으로 들어가 시작하고, 아래 단일수록 길고 넓다. 칸은 단 안쪽으로의 깊이 순으로 정확히 그 수만큼 고르고, 떠 있는 칸과 갇힌 빈칸이 없도록 고친다. 단의 가장자리 흔들림은 seed에서 나오고, 작은 트리(높이 12행 이하)에는 없다. 줄기는 가운데 아래로 맨 아래 행까지 내려오고, 크라운 밑이 양쪽 6칸 이상이면 3칸 굵기다. 별은 꼭대기, 오너먼트는 단마다 아랫자락을 따라 서로 붙지 않게 달린다. green day가 0이면 줄기와 별만 선다.
   - 격자: 크기는 트리에 맞춘다. 40:55 비율에 열은 홀수, 19행 이상이고, 트리가 높이의 86 %, 너비의 80 % 안에 든다.
   - 명암: 행마다 줄기 열을 축으로 돌린 복셀 트리를 왼쪽 위에서 비춰 칸마다 그늘 값을 구한다(그림자 0.4, 빛을 등진 정도 0.35, 둘레가 막힌 정도 0.25). 단의 아랫자락과 그 밑, 위 단에 가려지는 안쪽, 오른쪽이 어둡고, 빛 쪽 끝이 밝다. 날을 단계가 진한 순으로 그늘진 칸부터 놓는다. 날의 색은 그 날의 단계 색 그대로다. 3D의 뒤쪽 블록도 같은 그늘 값으로 단계 색을 받는다.
4. 같은 그림이 두 번 나간다. `tree.rows`는 `Pixels`가 그리는 상자 격자의 색이고, `tree.scene`은 GPU surface가 읽는 장면 문자열이다. `scene`은 한 줄에 레코드 하나로, 칸의 종류와 색, 칸마다 3D 블록 색(`stack`), 1년치 날의 주와 요일과 그 날이 된 칸, 눈송이와 그 눈송이가 된 빈 날을 담는다.

Exact의 데이터 모듈은 시계와 난수를 직접 읽을 수 없다. 그래서 `exactTime()`의 `seed`와 `epochAtZero`를 resource의 `with` 절로 넘기고, `tree.ts`의 `generator(seed)`가 단 가장자리의 흔들림, 오너먼트 자리와 색, 명암의 흩뿌림, 눈송이를 만든다. seed는 실행마다 새로 나온다.

트리 화면의 `grid` 안에는 트리 데이터가 오면 상자 격자(`boxes`)와 그 위를 덮는 `canvas surface=tree_scene(tree.scene, flat)`이 함께 생긴다. 캔버스는 등장 연출로 시작한다. 1년치 잔디 표가 1.3초 보이고(`calendar`), 초록 날들이 순서대로 자기 칸의 맨 앞 블록으로 날아가는 동안 카메라가 평면에서 3D로 돌고 줄기, 칸의 깊이, 오너먼트 공, 별이 자라난다(`gathering`, 2.9초). 빈 날은 하얗게 변해 눈송이로 떨어진다. 그다음이 `tree` 단계다. 모든 자세는 연출이 시작된 뒤의 초로 계산하므로 시계가 건너뛰어도 맞는 프레임이 나온다. 장면이 바뀌면(다른 사용자) 연출이 다시 시작된다. Reduce Motion이면 연출을 건너뛰고 눈까지 쌓인 트리로 시작한다.

surface는 레코드 `exactSurface("tree_scene")`로 단계(`stage`), 블록 수(`blocks`), 오너먼트 수(`ornaments`), 날 수(`days`), 눈송이 수(`flakes`), 눈 상태(`snow`: `waiting`, `falling`, `settled`)를 알리고, 호스트가 `presented`를 더한다. Contract는 `tree` 단계 전의 탭을 무시하고(`flip`), 그동안 캔버스를 `aria-busy`로 두고, 단계마다 `aria-description`을 쓴다.

`tree` 단계에서 캔버스를 탭하면 `flip`이 `flat`을 뒤집고, surface는 `bind`로 새 값을 받아 진행도를 목표로 부드럽게 쫓는다. 평면 시점은 깊이를 거의 0으로 접고(앞뒤 순서만 남긴다) 정면에서 보므로 칸마다 맨 앞 조각이 그 칸의 색으로 보인다. 3D 시점의 부피와 블록 색은 `stack` 레코드가 정한다. 행마다 잎과 줄기의 덩어리를 줄기 열을 축으로 돌린 깊이다. 오너먼트는 3D에서 칸 앞에 달린 공이고 평면에서는 자기 칸의 상자로 접힌다. 블록 면의 밝기와 별의 빛도 왼쪽 위에서 온다. 평면 시점과 상자 격자의 빈 칸은 밤하늘 한 색이라 칸 사이 격자 무늬가 없다. 별은 3D에서 입체 별이고 평면에서는 별 칸들로 바뀐다. 줄기는 3D에서만 맨 아래 잎보다 더 내려와 땅에 선다. 움직이는 것이 없으면 `render`가 `false`를 돌려 프레임을 더 그리지 않는다. 새 트리는 `afterFind`가 `flat`을 `false`로 돌려 3D로 시작한다.

WebGPU가 없거나 surface가 첫 프레임 전에 실패하면 캔버스가 보이지 않고 상자 격자와 DOM 눈이 보인다. 그때 캔버스가 탭을 가로채지 않도록 `presented`가 참이 될 때까지 캔버스를 `inert`로 둔다. 상자 격자는 0.6초 기다렸다가 나타난다. 캔버스는 그보다 먼저(실측 약 0.1초) 잔디 표를 내므로, 완성된 2D 트리가 잔디 표보다 먼저 비치지 않는다.

눈은 두 가지다. WebGPU가 있으면 눈송이는 장면 안의 작은 큐브다. 빈 날의 잔디 칸에서 출발해(빈 날이 모자라면 캔버스 위에서) 저마다의 깊이로 흔들리며 떨어지고, 줄기가 선 땅에 쌓인다. 시점을 바꾸면 같은 카메라로 함께 움직이고, 평면 시점에서는 맨 아래 행의 칸 중심보다 아래에 눕는다. 눈송이 수는 `365 - green days`다. 응답이 366일이면 가장 오래된 빈 날 하나는 눈이 되지 않고 사라진다. WebGPU가 없을 때와 홈 화면의 눈은 상자다. `Snow` 컴포넌트가 눈송이마다 격자 높이만큼 긴 투명 기둥을 두고, 그 바닥에 붙은 흰 상자를 `fall` keyframes로 위에서 내린다. 홈에서는 `infinite`로 반복하고, 트리에서는 한 번 내려 바닥에 쌓인다.

픽셀 아트 색은 다크 모드에서도 바뀌지 않아야 하므로 해당 줄 위에 `// exact-accept lower-colour-one-scheme` 주석으로 컴파일러 경고를 받아들였다. 그 밖의 배경과 글자색은 플랫폼에 맡긴다.

## 규칙

- 유저에게는 한국어로만 답한다.
