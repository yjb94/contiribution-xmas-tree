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
cargo fmt --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu   # gpu/ 포맷, verify가 unformatted라고 하면
cargo test --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu --release  # gpu/ 단위 테스트(장면 읽기, 조각, 등장 연출, 눈, 셰이더 검증), 약 30초
cargo test --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu --release snow_on_the_tree -- --nocapture   # 눈이 닿고 쌓이는 움직임의 측정값을 출력한다
bash netlify/build.sh                # 깨끗한 머신에서 dist/까지. Netlify의 빌드 명령이다
```

화면, 색, 문구를 바꾸기 전에는 `xmas-tree-design` 스킬(디자인 시스템)을 읽는다. 동작을 바꾼 뒤에는 `verify-xmas-tree` 스킬로 검증한다.

## 설정

`app.json`의 `env`에 선언된 값은 빌드 때 `app.ts`에 인라인된다. 환경 변수, `.env.local`, `.env` 순으로 읽는다. 모든 값이 클라이언트에 실려 나간다.

- `GITHUB_TOKEN`: GitHub GraphQL API의 Bearer 토큰. 없으면 모든 조회가 실패한다.
- `SITE_URL`: 네이티브 호스트에서 공유 링크의 앞부분. 기본값은 `http://127.0.0.1:8765`다. 웹에서는 쓰이지 않는다. 웹은 `modules/web/index.js`가 답하는 페이지의 실제 origin을 쓴다.

## 배포

Netlify가 push마다 사이트를 빌드한다. `netlify.toml`의 `command`가 Netlify UI에 저장된 빌드 명령보다 우선하므로 UI 설정과 상관없이 `netlify/build.sh`가 돈다.

- 스크립트는 Exact 커밋과 Bun 버전을 `exact.mjs`에서 읽는다. `bun exact.mjs update`로 Exact를 올려도 스크립트는 고치지 않는다.
- Bun과 rustup이 없으면 설치하고, Exact를 `~/.cache/exact-checkout/<commit>`에 얕게 받은 뒤 `setup --platform web`과 `web-build --out dist`를 돈다. `EXACT=`로 기존 체크아웃을 넘길 수 있고, 커밋이 다르면 멈춘다.
- 토큰은 Netlify 환경 변수 `GITHUB_TOKEN`에서 읽는다. 없으면 Expo 시절 이름인 `EXPO_PUBLIC_GITHUB_API_KEY`를 쓴다. 둘 다 없으면 빌드가 멈춘다.
- 캐시 없는 빌드가 12코어 Mac에서 6~7분 걸렸다. Netlify의 기본 빌드 제한은 15분이다. Netlify 로그의 `==> [  Ns]` 줄이 단계별 경과 시간이다.
- `bun exact.mjs serve dist`를 앱 디렉터리에서 띄우면 소스가 바뀌었다고 보고 지금 환경으로 dist/를 다시 빌드할 수 있다. 토큰 없이 띄우면 토큰 없는 사이트가 된다.

## 아키텍처

앱은 아래 파일들이 전부다.

- `app.contract`: 화면. 라우트는 `home "/"`와 그 아래 `tree "/tree"` 둘이다. 트리 화면의 사용자는 쿼리 `?userName=`에서 읽는다. 웹 창이 430pt보다 넓으면(`framed`) 앱은 iPhone Air 프레임 안의 420 x 912pt 화면에 폰과 똑같이 놓인다. 라우트는 `main`의 자식이어야 해서 감쌀 수 없으므로, 두 라우트와 구석의 층이 각각 창 가운데에 같은 배율(`fit`)로 놓이고 화면의 모서리 경로(`clip`)로 잘린다. 프레임 안에서는 상태 바와 홈 인디케이터 자리(62pt, 34pt, `insetTop`, `insetBottom`)를 비킨다. 토큰은 디자인 스킬의 폰 프레임 절에 있다.
  - 홈: WebGPU가 있으면 3D 장면(`home_scene`)이다. 장면이 0.3초 안에 그려지지 않으면 로더(3x3 칸이 열마다 켜진다)가 뜨고, 그려지면 평평한 제목이 곧바로 글자 나무로 일어나며, 1.3초 뒤 전환이 나온다(`slow`, `risen`, `ready`). 5초 안에 그려지지 않으면 2D 홈이 대신 선다(`gaveUp`). WebGPU가 없으면 2D 홈뿐이다. 2D 홈은 밤하늘 위에 제목이 초록 칸으로만 쓰여 있다. 그 아래에 라벨 없는 유리 입력창(placeholder `GitHub username`)과 snow색 primary 유리 버튼 `Let it snow`가 있다. 둘은 좌우 여백 13px만 남기고 화면 너비를 다 쓴다. 없는 사용자면 문장 없이 폼이 한 칸씩 좌우로 흔들리고 `haptic("error")`가 울린다.
  - 트리: 라우트가 `navigationBar="transparent"`라 장면이 바 밑까지 이어진다. 바(`header`)에는 유리 Back, 제목 `@<name>`, 부제 `<총합> contributions`가 있다. 공유는 `exactPage().canShare`면 `share(url=…)`로 공유 시트를 열고, 아니면 링크를 복사하고 버튼을 1초 동안 체크 표시로 바꾼다. 2D/3D 전환과 공유는 두 라우트 위에 하나만 있는 오른쪽 위 구석(`corner`, `glassGroup`)에 있다. 홈에는 전환만, 트리에는 전환과 그 오른쪽의 공유가 있다. 전환은 두 라우트에 걸친 한 요소라 트리로 가는 순간에도 제자리에 있고, 공유가 전환이 있던 구석에서 자라 나오며 전환을 왼쪽으로 민다. 돌아오면 공유가 줄어들고 전환이 구석으로 미끄러져 돌아온다(웹은 `share-in`/`share-out`과 layout transition의 대역, Reduce Motion이면 바로). 구석 줄은 layout transition이 전환을 움직이도록 화면 위쪽 전체에 걸쳐 있고, 뒤로 갈 때 공유는 라우트보다 1ms 늦게 빠진다. 장면이 그려지면 전환이 나온다. 로드가 실패하면 장면 자리에 `EmptyState`와 유리 `Go back`이 있다.
  - 유리 컨트롤은 `GlassAction`, `GlassRound`, `GlassField` 세 컴포넌트다. App의 `derive glass`가 웹이 아니면 Exact의 Liquid Glass(`buttonStyle`, `backgroundMaterial`)를, 웹이면 손으로 그린 대역(Reduce Transparency면 불투명한 `frosted`)을 고른다. 레시피는 `xmas-tree-design` 스킬에 있다.
- `app.ts`: 데이터 모듈. Contract가 부르는 source 세 개(`loadHome`, `loadTree`, `findUser`)에 답한다. GitHub 호출, 눈송이 생성, 상자 격자 색과 GPU 장면 문자열(트리의 `scene()`, 홈의 `homeScene()`) 작성이 여기 있다. 밤하늘, 눈, 홈 들판의 색은 여기에 있다. 홈 장면은 `LETTERING`을 빈 행으로 줄을, 빈 열로 글자를 나누고, 줄마다 10칸씩 다른 깊이에 둔다. 서 있는 잎은 글자의 맨 윗행이 green-1, 나머지가 green-2~4이고, 누운 잎은 2D 제목의 그 칸 색이다.
- `tree.ts`: 트리 알고리즘. 순수 함수이고 무작위는 넘겨받은 `next`(`generator(seed)`)에서만 나온다. `plant(days, next)`가 잎, 오너먼트, 별, 줄기를 놓은 격자와 격자 크기, 날마다 그 날이 된 칸(`homes`)과 그 칸의 그늘 값(`shade`), 3D 칸마다 뒤에서 앞으로의 블록 색(`stacks`)을 돌려준다. 트리의 칸 색과 격자 비율은 여기에만 있다.
- `tree.test.ts`: `bun test`로 도는 `tree.ts`의 성질 테스트(잎 수, 3단 이상, 아래 단이 더 넓음, 떠 있는 칸과 구멍 없음, 줄기와 별의 자리, 오너먼트, 명암 정렬, 같은 seed면 같은 그림, green day 0일).
- `constants.ts`: 홈 화면 글자의 좌표.
- `modules/web/index.js`: 웹 페이지 모듈. 데이터 모듈은 페이지를 볼 수 없어서, `loadTree`가 `native.later`로 여기에 페이지의 origin을 묻고, `loadHome`이 브라우저에 WebGPU 어댑터가 있는지(`gpu`) 묻는다. 네이티브 호스트는 `gpu`를 참으로 본다.
- `app.test.contract`: 테스트. 파일 첫 줄의 `answer fetch`가 GitHub 응답을 가짜로 넣는다.
- `gpu/`: 홈과 트리 화면의 장면을 그리는 GPU 모듈(Rust, wgpu). Exact가 `.exact/gpu/`에 workspace를 만들어 빌드한다.
  - `src/lib.rs`: surface `tree_scene`과 `home_scene`을 등록한다.
  - `src/draw.rs`: 두 장면이 함께 쓰는 그리기. 셰이더의 파이프라인(밤하늘, 블록, 공, 별)을 기기와 타깃 형식마다 한 번만 만들어 나눠 쓰고, 캔버스마다 uniform, 인스턴스, 타깃을 둔다. 이것이 트리 화면의 미리 불러오기다. 웹에서 한 GPU 모듈의 캔버스들은 기기 하나를 함께 쓴다(Exact의 `host/web/gpu-glue.js`). 그래서 홈 캔버스가 첫 프레임에 wasm을 받고 기기를 만들고 트리가 쓸 공과 별까지 모든 파이프라인을 지어 두면, 트리 캔버스는 지어진 것을 그대로 쓴다. 따로 데우는 surface는 없다. WebGPU가 없는 홈은 캔버스가 없으므로 아무것도 받지 않는다.
  - `src/home.rs`: 홈의 세계. `app.ts`의 `homeScene()`이 쓴 문자열(형식은 파일 머리 주석)을 읽어 제목의 글자마다 나무 하나(그 글자의 칸이 잎, 가운데 열 밑에 줄기), 세 줄을 세 깊이에 세운다. 글자가 뒤로 누워 평평한 제목의 칸이 되는 자세, 원근 카메라(3D는 36도로 내려다보고 평면은 똑바로 내려다본다), 안개, 들판, 끝없이 내리는 눈송이를 정한다.
  - `src/home_scene.rs`: 홈 surface 본체. 입력은 장면, 평면으로 눕힐지, 홈이 위에 있는지 셋이다. 1.1초 동안 일정한 빠르기로 눕고 일어서며 글자는 왼쪽부터 차례로 기운다. 글자가 반쯤 기울면 눈에게 단단해지거나 비워져, 그 위의 눈이 떨어진다. 눈은 이미 내리고 있던 것처럼 시작한다. 40송이가 땅에 쌓여 있고, 35송이가 하늘 높이 곳곳에서 다 자란 채 떨어지고 있으며, 눈의 시계는 쌓인 눈이 멈춘 때부터 간다. 그 뒤로 초당 10송이가 끝없이 내리고 알갱이가 12000개를 넘으면 가장 오래된 드러난 알갱이부터 녹는다. 홈이 가려져 있으면 그리지 않고 눈의 시계도 멈춘다. 레코드는 `view`, `letters`, `snow`다. 탭은 받지 않는다.
  - `src/scene.rs`: `app.ts`가 쓴 장면 문자열을 한 번 읽어 칸(종류와 색), 칸마다 3D 블록 색(`stack`), 날(잔디 표 자리와 그 날이 된 칸), 눈송이로 바꾼다. 형식은 파일 머리 주석에 있다.
  - `src/world.rs`: 칸을 그 칸의 `stack`대로 3D 조각(블록, 오너먼트 공, 별)으로 쌓고, 조각마다 등장하는 방식, 하늘이 된 잔디 표, 눈송이가 하늘에서 풀리는 때와 자리, 탭한 자리에서 내리는 눈송이를 정한다.
  - `src/snow.rs`: 눈 시뮬레이션. 공간을 칸의 1/5 크기 단위로 나눈 격자에 트리와 땅을 채우고, 그 위로 눈송이 결정과 알갱이를 1/30초 틱으로 움직인다. 홈을 위해 채운 곳을 다시 비우고(`open`, 그 위 알갱이가 깨어 떨어진다), 채울 때 그 자리의 알갱이를 위로 밀어내고, 오래된 알갱이를 녹인다(`melt`).
  - `src/intro.rs`: 등장 연출의 단계와 시간표, 잔디 표의 배치.
  - `src/view.rs`: 잔디 표를 정면으로 보는 평면 시점과 3D 시점의 카메라, 등장 연출에서 그 사이의 보간.
  - `src/tree_scene.rs`: surface 본체. 시계, 탭을 눈송이로 바꾸기, 2D/3D 전환의 카메라 회전, 레코드 발행, 렌더 패스.
  - `src/tree_scene.wgsl`: 두 장면이 함께 쓰는 블록, 공, 별, 밤하늘 셰이더. 블록은 눈에서 먼 만큼 밤하늘색으로 흐려진다(홈의 안개, 트리는 끈다). 웹 빌드는 이 crate를 `dist/gpu_bg.wasm`으로 낸다. 루트의 `rust-toolchain.toml`과 `.cargo/config.toml`은 Exact가 생성하고 gitignore돼 있다. 이 crate는 Exact의 lock에 더하는 의존성이 없어서 `Cargo.gpu.lock`이 없다.
  - `fixtures/`: 눈 측정 테스트가 쓰는 장면 문자열 세 개(거의 다 초록, 절반쯤, 드문 해). `bun gpu/fixtures/make.ts`가 `app.ts`에 가짜 GitHub 응답을 넣어 다시 만든다.

데이터 흐름:

1. 홈에서 제출하면 `findUser` mutation이 GitHub를 조회한다. 성공하면 `afterFind`가 `/tree?userName=<name>`을 push하고, 실패하면 `refused`를 0.4초 켜서 폼을 흔들고 홈에 머문다.
2. 트리 화면의 `tree` resource가 `loadTree(userName)`을 부른다. `app.ts`는 사용자명별 조회 Promise를 `fetched` Map에 기억하므로 1의 응답을 다시 쓴다. 딥링크로 열면 여기서 처음 조회한다.
3. `tree.ts`의 `plant`가 트리를 짓는다. contribution이 있는 날 하나가 잎 하나다.
   - 모양: 크라운은 잎과 오너먼트 수만큼의 칸으로 된 3~5단 전나무다. 단 수는 트리 높이로 정한다. 각 단은 아래로 넓어지는 원뿔이고 마지막 행에서 가장 넓다. 큰 트리에서는 그 끝이 아래로 처진다. 다음 단은 그 아래 행에서 안쪽으로 들어가 시작하고, 아래 단일수록 길고 넓다. 칸은 단 안쪽으로의 깊이 순으로 정확히 그 수만큼 고르고, 떠 있는 칸과 갇힌 빈칸이 없도록 고친다. 단의 가장자리 흔들림은 seed에서 나오고, 작은 트리(높이 12행 이하)에는 없다. 줄기는 가운데 아래로 맨 아래 행까지 내려오고, 크라운 밑이 양쪽 6칸 이상이면 3칸 굵기다. 별은 꼭대기, 오너먼트는 단마다 아랫자락을 따라 서로 붙지 않게 달린다. green day가 0이면 줄기와 별만 선다.
   - 격자: 크기는 트리에 맞춘다. 40:55 비율에 열은 홀수, 19행 이상이고, 트리가 높이의 86 %, 너비의 80 % 안에 든다.
   - 명암: 행마다 줄기 열을 축으로 돌린 복셀 트리를 왼쪽 위에서 비춰 칸마다 그늘 값을 구한다(그림자 0.4, 빛을 등진 정도 0.35, 둘레가 막힌 정도 0.25). 단의 아랫자락과 그 밑, 위 단에 가려지는 안쪽, 오른쪽이 어둡고, 빛 쪽 끝이 밝다. 날을 단계가 진한 순으로 그늘진 칸부터 놓는다. 날의 색은 그 날의 단계 색 그대로다. 3D의 뒤쪽 블록도 같은 그늘 값으로 단계 색을 받는다.
4. 같은 그림이 두 번 나간다. `tree.rows`는 `Pixels`가 그리는 상자 격자의 색이고, `tree.scene`은 GPU surface가 읽는 장면 문자열이다. `scene`은 한 줄에 레코드 하나로, 칸의 종류와 색, 칸마다 3D 블록 색(`stack`), 1년치 날의 주와 요일과 그 날이 된 칸, 눈송이와 그 눈송이가 된 빈 날을 담는다.

Exact의 데이터 모듈은 시계와 난수를 직접 읽을 수 없다. 그래서 `exactTime()`의 `seed`와 `epochAtZero`를 resource의 `with` 절로 넘기고, `tree.ts`의 `generator(seed)`가 단 가장자리의 흔들림, 오너먼트 자리와 색, 명암의 흩뿌림, 눈송이를 만든다. seed는 실행마다 새로 나온다.

트리 화면의 `grid` 안에는 트리 데이터가 오면 상자 격자(`boxes`)와 DOM 눈이 생긴다. `grid`는 바 아래 남은 자리의 가운데에 있다. 캔버스 `canvas surface=tree_scene(tree.scene, flat, gridX, gridY, gridW, underBar)`는 라우트를 꽉 채워 투명한 바 밑까지 깔리고(바는 `z-index=1`로 그 위에 있다), 하늘과 눈이 화면 끝까지 간다. 트리는 그 안에서 `grid`가 있는 자리에 그려진다. `place` 액션이 `frame("grid")`와 `frame("tree-screen")`을 재어 `grid`의 가운데와 너비를 화면에 대한 비율로 surface에 넘기고(`task placing`, 창 크기와 `shown`이 바뀔 때마다), surface는 카메라의 clip 공간을 그 자리로 옮기고 탭의 자리를 거꾸로 옮긴다(`tree_scene.rs`의 `Placement`). 같은 액션이 `frame("bar")`로 바(`header`, 아래 패딩 13px 포함)의 아래 끝을 재어, 그 높이를 `grid`의 눈금(위 끝 1, 아래 끝 -1)으로 `underBar`에 넘긴다. 장면은 연출이 시작될 때 그 값으로 하늘의 먼 끝을 3D 시점에서 그 높이에 둔다(`World::under`). 그래서 잔디 표가 눕는 하늘과 눈이 풀리는 자리는 화면과 프레임 크기에 상관없이 바 바로 밑이다. 연출 중에 창 크기가 바뀌어도 하늘은 처음 잰 자리에 있고, 트리가 서면 하늘은 없다. 비율이 오기 전에는 캔버스를 만들지 않는다. 캔버스는 등장 연출로 시작한다. 1년치 잔디 표가 1.3초 보이고(`calendar`), contribution이 가장 많은 날들이 그 자리에서 스프링으로 튀어 오르며 오너먼트 공이 된다(`highlight`, 1.2초, green day가 없으면 건너뛴다). 그다음 `gathering`에서 카메라가 평면에서 3D로 1.6초 동안 돌고, 그동안 잔디 표가 한 장으로 들려 올라가 바 바로 밑에 하늘로 눕는다. 하늘이 멈추면 초록 날들이 맨 아래 행부터 자기 칸으로 떨어지고(행마다 최대 0.25초씩 어긋나며 0.7초 동안), 줄기가 아래에서부터 서고, 칸의 뒤쪽 블록과 별이 자라난다. 오너먼트는 평면의 공에서 3D 공이 된다. 빈 날은 하늘에 남아 하나씩 하얗게 변한 뒤 눈송이로 풀리고, 하늘은 남지 않는다. 눈송이는 하늘이 멈춘 뒤 0.3초부터 제 차례(`delay` x 2.5초)에 풀리되, 트리 위의 것은 그 밑의 트리가 닿기 전에 다 서는 때까지 기다린다. 기다리는 동안 차례가 온 것들은 그때 함께 풀리므로, 트리가 다 설 무렵이면 1년치 눈의 5분의 1 이상이 이미 내리고 있다(`the_snow_is_falling_in_earnest_by_the_time_the_tree_stands`). 대부분이 트리 위에 있는 해는 하늘이 멈춘 뒤 약 1.3초에 첫 눈송이가 풀린다. 그다음이 `tree` 단계다(calendar부터 실측 약 7초). 모든 자세는 연출이 시작된 뒤의 초로 계산하므로 시계가 건너뛰어도 맞는 프레임이 나온다. 장면이 바뀌면(다른 사용자) 연출이 다시 시작된다. Reduce Motion이면 연출을 건너뛰고 눈까지 쌓인 트리로 시작한다.

surface는 레코드 `exactSurface("tree_scene")`로 단계(`stage`), 블록 수(`blocks`), 오너먼트 수(`ornaments`), 날 수(`days`), 1년치 눈송이 수(`flakes`), 탭으로 더한 눈송이 수(`dropped`), 쌓인 알갱이 수(`grains`)와 그중 트리 위의 수(`perched`), 눈 상태(`snow`: `waiting`, `falling`, `settled`), 시점(`view`: `3d`, `turning`, `flat`)을 알리고, 호스트가 `presented`를 더한다. Contract는 그동안 캔버스를 `aria-busy`로 두고, 단계마다 `aria-description`을 쓴다.

`tree` 단계에서 캔버스를 탭하면 포인터가 가리킨 자리에서 눈송이 6개가 0.08초 간격으로, 1.2칸 너비 안에 조금씩 떨어져 풀린다. 누른 채 있으면 그 6개 뒤로도 손을 뗄 때까지 0.08초마다 하나씩 더 풀리고, 끌면 풀리는 자리가 포인터를 따라간다(`tree_scene.rs`의 `Press`, `world.rs`의 `drop`). 앞의 6개는 누른 뒤 첫 프레임에 한꺼번에 장면에 들어가고, 그 뒤의 것은 제 차례가 온 프레임에 그때의 포인터 자리로 들어간다. 누르고 있는 동안은 장면이 쉬지 않는다. 그 자리의 깊이는 트리 축을 지나는 평면이고, 그 자리가 트리나 쌓인 눈 속이면 눈 쪽으로 빈 곳까지 당긴다. 앞서 풀린 눈송이가 그사이 그 자리에 내려앉았으면, 풀리는 순간 다시 보는 사람 쪽으로 빈 곳까지 당긴다. 키보드(Enter, Space)로 누르면 트리 꼭대기 위에서 풀리고, 누르고 있으면 같은 식으로 이어진다(반복 keydown은 같은 누름이다). 그 전 단계의 누름은 무시한다. 장면은 눈송이 750개의 알갱이(9750개)까지만 받고, 그 뒤의 누름은 아무것도 더하지 않으며 누르고 있던 것은 조용히 끝난다. Reduce Motion이면 누른 눈은 지나간 자리를 따라 바로 쌓인 채로 나타난다.

2D/3D 전환(`mode-toggle`)은 `drawn.presented`가 참일 때만 나온다. App의 `state flat`이 surface의 둘째 입력이다. `flat`이 켜지면 surface가 카메라를 0.8초 동안 평면 시점으로 돌리고(`pose`가 블록의 깊이를 접어 칸마다 상자 하나로 만든다), 캔버스는 0.7초 뒤부터 0.3초 동안 사라져 그 아래의 같은 칸 격자를 드러낸다. 꺼지면 캔버스가 0.3초 동안 평면으로 나타난 뒤 카메라가 3D로 돈다. 캔버스와 DOM 눈은 숨겨져도 마운트된 채라 연출과 눈은 처음부터 다시 하지 않는다. Reduce Motion이면 바로 바뀐다. 블록 색은 `stack` 레코드가 정한다. 블록 면의 밝기와 별의 빛은 왼쪽 위에서 온다. 면의 밝기는 윗면을 1로 왼쪽 0.95, 앞 0.6, 오른쪽 0.5, 뒤 0.5, 아랫면 0.4이고(시안의 Lambert 조명), 빛을 덜 받는 면일수록 밤빛 `#b8c2ff` 쪽으로 푸르러진다(밝기는 지킨 채, 윗면의 절반이면 다 푸르다). 이 명암은 홈과 트리의 블록에 쓰인다. 눈(알갱이와 떨어지는 결정의 큐브)은 같은 순서를 0.85~1 사이로 좁혀 받고 푸르러지지 않아 어느 면에서나 희다. 셰이더는 인스턴스 색의 알파가 0인 것을 눈으로 본다(`Instance::snow`). 평면 시점(전환의 끝)에서는 원래 색 그대로라 2D 격자와 맞는다. 오너먼트 공과 별은 따로 칠한다. 줄기는 맨 아래 잎보다 더 내려와 땅에 선다. 움직이는 것이 없으면 `render`가 `false`를 돌려 프레임을 더 그리지 않는다. 쉬던 장면에 탭이 오면 눈의 시계를 먼저 지금까지 따라잡은 뒤 눈송이를 내보내므로, 쉬던 시간만큼 한꺼번에 떨어지지 않는다.

WebGPU가 없거나 surface가 첫 프레임 전에 실패하면 캔버스가 보이지 않고 상자 격자와 DOM 눈이 보인다. 그때 캔버스가 탭을 가로채지 않도록 `presented`가 참이 될 때까지 캔버스를 `inert`로 둔다. 상자 격자는 0.6초 기다렸다가 나타난다. 캔버스는 그보다 먼저(실측 약 0.1초) 잔디 표를 내므로, 완성된 2D 트리가 잔디 표보다 먼저 비치지 않는다. 캔버스가 첫 프레임을 내면 DOM 눈은 투명해지고 다시 보이지 않는다. 2D로 바꿔도 캔버스가 그대로 2D다. 카메라가 정면 평면 시점으로 돌아 블록이 칸이 되고, 눈은 같은 시뮬레이션의 같은 결정과 알갱이가 그 시점에서 그려지므로 내리던 눈도 1:1로 이어진다. 2D에서도 누르면 눈이 내린다. 그 깊이는 평면 시점의 축 평면(z = 0)이고, 그 자리가 막혔으면 보는 사람 쪽(+z)으로 당긴다(`World::drop`의 `t`).

눈은 두 가지다. WebGPU가 있으면 눈은 `src/snow.rs`의 시뮬레이션이다.

- 눈송이는 작은 큐브 13개로 된 점 결정이고, 무늬는 세 가지이며 폭은 약 1.3칸이다. 큐브 하나가 닿은 뒤의 알갱이 하나다. 알갱이는 단위 칸(칸의 1/5) 크기이고, 떨어지는 큐브는 그 0.8배다. 하늘에서 풀린 것은 제 칸 크기에서, 탭으로 풀린 것은 작은 점에서 0.5초 동안 자라며, 판이 보는 사람 쪽을 향한 채 제 평면에서 돌고 나부낀다. 중력, 공기 저항, 결정론적인 바람으로 떨어지고 위로 오르지 않는다. 수는 `365 - green days`다. 응답이 366일이면 가장 오래된 빈 날 하나는 눈이 되지 않고 사라진다.
- 결정은 틱마다 다음 자리와 그 사이 반 틱 자리에서 큐브 하나하나의 상자가 트리, 땅, 멈춘 알갱이에 닿는지 본다. 닿으면 바람을 빼고 곧장 아래로, 그래도 닿으면 낙하 거리의 절반, 1/4, 1/8까지 다가간 뒤 멈춘다. 멈춘 자리에서 큐브마다 그 큐브가 있던 단위 칸의 알갱이가 된다(그 칸이 차 있으면 가장 가까운 빈 칸). 떨어지고 있는 알갱이나 그 위에 얹힌 알갱이는 결정을 받치지 않는다.
- 알갱이는 9틱 동안 제 큐브의 모양과 기울기에서 네모난 알갱이로 바뀌고, 그동안 제 칸으로 옮겨 가면서 함께 떨어진다. 그 사이 큐브가 옆 칸의 트리 모서리에 걸리면 네모가 될 때까지 그 모서리에 얹혀 있다.
- 알갱이는 끈적한 falling sand다. 아래가 비면 정지 상태에서 중력으로 빨라지며(초당 최대 4.5칸) 떨어지고, 한 틱에 한 단위 칸을 넘지 않으며, 가는 도중도 그려진다. 아래 칸에서 떨어져 나가는 알갱이 바로 뒤를 따라간다. 멀리 떨어진 알갱이는 가끔 몇 번 옆으로 미끄러진다. 모서리 밖으로 먼저 나간 뒤 떨어지고, 대각선으로는 양옆이 비어 있을 때만 간다. 트리나 땅에 붙어 내려앉은 알갱이는 잘 미끄러지지 않는다.
- 모든 결정이 내려앉고 알갱이가 다 멈추면 장면도 멈춘다. 그려지는 프레임은 시뮬레이션보다 한 틱 늦어서, 화면에 나오는 자세는 모두 지난 틱이 검사한 것이다.
- `snow_on_the_tree_moves_on_smoothly_and_lands_where_it_touches` 테스트가 이것을 잰다. 세 fixture를 seed 세 개로 돌리고, 쌓인 뒤 탭 세 번까지 넣어 60fps 프레임마다 모든 조각을 따라간다. 프레임당 이동이 1/6칸 이하인지, 트리 블록 속으로 0.01칸 넘게 들어간 조각이 없는지, 결정이 받쳐 주는 것에서 0.1칸 안에서만 풀리는지, 그려지기 전에 풀린 결정이 없는지 본다. 이 아홉 번은 `--release`에서만 돈다. `verify`는 테스트를 debug 빌드로 돌리는데 거기서는 눈이 100배쯤 느리므로, debug 빌드에서는 거의 다 초록인 해를 seed 하나로만 따라간다(5초 안팎).

WebGPU가 없을 때(트리와 홈)의 눈은 상자다. `Snow` 컴포넌트가 눈송이마다 격자 높이만큼 긴 투명 기둥을 40열 중 한 열에 두고, 그 바닥에 붙은 흰 상자를 `fall` keyframes로 위에서 내린다. 기둥은 `steps(64)`로 한 칸씩 내려온다. 홈에서는 `infinite`로 반복하고, 트리에서는 한 번 내려 바닥에 쌓인다. Reduce Motion이면 홈의 눈은 떨어지던 자리에 멈추고(`paused`와 음수 지연), 트리의 눈은 바닥에 놓인다. 홈의 눈은 제목과 폼 뒤로 내리고, 제목 칸 사이로 보인다.

픽셀 아트 색은 다크 모드에서도 바뀌지 않아야 하므로 해당 줄 위에 `// exact-accept lower-colour-one-scheme` 주석으로 컴파일러 경고를 받아들였다. 두 라우트는 밤하늘이라 `color-scheme="dark"`로 고정했고, 플랫폼의 바와 유리 컨트롤은 두 모드에서 같게 그려진다. 트리 라우트는 `color="-exact-label"`도 쓴다. 웹에서는 밝은 페이지가 물려준 검은 글자색이 다크 서브트리에 그대로 남아, `EmptyState`의 제목이 밤하늘 위에 검게 그려졌기 때문이다.

## 규칙

- 유저에게는 한국어로만 답한다.
