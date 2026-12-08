# Contribution tree

사용자명을 제출하면 앱은 GitHub에서 1년치 contribution을 가져와 `/tree?userName=<name>`으로 이동하고, 밤하늘 격자 위에 초록 잎 픽셀로 트리를 그린다. WebGPU가 있으면 같은 트리를 캔버스에 3D 블록으로 그리고, 트리를 탭할 때마다 평면 시점과 3D 시점 사이를 부드럽게 오간다. contribution이 없던 날 수만큼 눈이 내려 격자 바닥에 쌓이고, 통계가 3초 뒤부터 한 줄씩 나타난다.

## Sub-features

- `tree-submit-button`은 `submit` 버튼으로 트리 화면에 도달한다.
- `tree-submit-enter`는 입력창에서 Enter로 같은 곳에 도달한다.
- `tree-deeplink`는 URL을 직접 열어 트리 화면이 스스로 데이터를 가져오게 한다.
- `tree-stats`는 `Total Contributions`, `Green days`, `Snowy days`, `Merry Christmas!`를 보여준다.
- `tree-render`는 잎 픽셀, 별과 장식, 줄기, 눈을 그린다.
- `tree-scene`은 그 트리를 3D 블록으로 그리고, 탭하면 평면 시점(상자 격자와 칸마다 같은 색)으로, 다시 탭하면 3D로 돌아간다. WebGPU가 없으면 상자 격자가 그대로 보인다.
- `tree-error`는 딥링크의 로드가 실패했을 때 `Couldn't load this tree.`와 `Go back`을 보여준다.

## How to get to it (user POV)

- 홈에서 사용자명을 입력하고 `🎄Let it snow!`를 누른다.
- 홈에서 사용자명을 입력하고 Enter를 누른다.
- `/tree?userName=<name>`을 직접 연다(공유된 링크로 들어오는 경로다).
- 트리 화면에서 트리를 탭하거나, 포커스를 두고 Enter나 Space를 누른다(`tree-scene`).

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **버튼 제출.** `the button opens the tree with stats computed from GitHub's reply` 테스트. `total`이 `Total Contributions: 11`, `green`이 `Green days: 4`, `snowy`가 `Snowy days: 361`이고 `draft`가 비었는지 확인한다.
- **Enter 제출.** `Enter submits too` 테스트.
- **딥링크.** `a tree link opens on its own` 테스트가 `at "/tree?userName=octo"`로 연다.
- **1년치 트리.** `a full year draws a tree and one snowflake per day without a contribution` 테스트. 통계가 1573, 257, 108이고 눈송이가 108개이며, 20초 뒤 첫 눈송이와 마지막 눈송이(`tree-flake-f0`, `tree-flake-f107`)의 아래쪽이 `grid`의 아래쪽과 같은지 확인한다. `verify web --shots <dir>`가 쓰는 `web-t7-*.png`를 열어 남색 격자 위의 초록 트리, 꼭대기의 노란 별, 빨강과 파랑 장식, 갈색 줄기, 바닥에 쌓인 눈을 확인한다.
- **live.** `bun exact.mjs agent web "type username torvalds" "tap submit" "clock data" "clock +9000" "state tree.total" "state tree.green" "screenshot .exact/evidence/live-tree.png"`를 실행한다. 스크린샷의 통계가 `state` 값과 같아야 한다.
- **시점 전환.** `tapping the tree turns it flat and back, and the next tree starts in 3D` 테스트. `scene`을 탭할 때마다 `flat`이 뒤집히고, 평면에서 뒤로 갔다가 다시 제출한 트리는 3D(`flat == false`)로 시작한다.
- **3D 장면의 그림.** `.claude/skills/verify-xmas-tree/scripts/scene-live.sh [githubUser]`를 실행한다. 모든 줄이 `PASS`이고 마지막 줄이 `scene-live: all PASS`여야 한다. 증거 디렉터리의 `1-3d.png`(3D), `2-frames/`(클릭 뒤 2.5초의 모든 프레임), `3-flat.png`(평면), `5-no-webgpu-page.png`(WebGPU를 끈 화면)를 직접 열어 본다.
- **블록 수.** `bun exact.mjs agent web --url "/tree?userName=torvalds" "clock data" "clock settle" "state drawn"`이 `presented true`와 `blocks <n>`을 출력한다(2026-12-08 torvalds 355 green days에서 3912).

## Gotchas

- agent의 live 구동과 진짜 브라우저는 같은 사용자에게 다른 숫자를 보일 수 있다(2026-12-08 `torvalds`: agent 2929, Chrome 3910). agent가 시계를 고정해 조회 기간이 달라지는 것으로 추정하며 확인하지 않았다. live 구동에서는 화면 숫자를 같은 실행의 `state tree` 값과만 비교한다.
- 눈송이 수와 `Snowy days`는 원본 앱처럼 `365 - green days`다. 응답이 365일이 아니면 실제 빈 날 수와 다르다. 의도된 동작이다.
- `tree-error`를 다루는 테스트는 아직 없다.
- 트리 가장자리와 장식 위치는 실행마다 다른 seed에서 나온다. 같은 사용자라도 스크린샷이 픽셀 단위로 같지 않다.
- 잎 픽셀 수는 green days보다 적을 수 있다. 격자에 못 들어간 날은 장식 수로 넘어간다.
- 홈에서 제출하면 GitHub 조회는 한 번만 일어난다. 데이터 모듈이 사용자명별로 응답을 기억하고 트리 화면이 그것을 다시 쓴다. 같은 세션에서 같은 사용자를 다시 열면 새 contribution이 반영되지 않는다.
- fixture는 `fake-week`, `fake-year`, `active-user`다. 되돌릴 것은 없다.
- 3D 장면은 `gpu/src/tree_scene.rs`가 그린다. 행마다 가운데 열(`drawTree`가 줄기를 세우는 열)에서 가장 먼 칸까지의 거리 r을 구하고, 그 열에서 dx 떨어진 칸은 앞뒤로 `floor(sqrt(r² - dx²))`개씩 같은 색 블록을 쌓는다. 그래서 장식 색이 앞뒤로 이어진 막대로 보인다. 의도된 동작이다.
- 상자 격자(`Pixels`)는 WebGPU가 있어도 캔버스 아래에 그대로 있다. 캔버스가 그 위를 덮는다. 캔버스가 첫 프레임을 내기 전(`drawn.presented`가 false)에는 캔버스가 `inert`라서 탭이 상자 격자로 간다. WebGPU가 없는 브라우저에서는 끝까지 그렇다.
- `scene-live.sh`는 판정 전에 상자 격자와 눈을 페이지 스타일로 숨긴다. 캔버스가 그리지 않으면 평면 비교가 실패하게 하려는 것이다. 사람이 보는 화면에서는 눈이 캔버스 위에 내린다.
- 전환은 데모처럼 목표를 초당 4배 속도로 쫓고 그 값을 cubic ease에 넣는다. 눈에 보이는 움직임은 클릭 뒤 약 0.4초에 끝나고, 1.5초 안팎까지 1 % 미만의 픽셀이 더 바뀐다. 그 뒤로는 프레임을 그리지 않는다.
- Reduce Motion이면 전환이 즉시 끝난다. Exact가 `Surface::reduced_motion`으로 알려 준다.
- `verify web`과 `test web`은 GPU가 있는 Chrome for Testing으로 돈다. 그래서 테스트에서도 캔버스가 첫 프레임을 내고 `scene`을 탭할 수 있다. GPU가 없는 환경에서는 `scene`이 `inert`로 남아 시점 전환 테스트가 `hidden or inert`로 실패할 것으로 추정한다(확인하지 않았다).
