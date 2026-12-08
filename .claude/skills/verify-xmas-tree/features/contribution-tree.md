# Contribution tree

사용자명을 제출하면 앱은 GitHub에서 1년치 contribution을 가져와 `/tree?userName=<name>`으로 이동한다. WebGPU가 있으면 캔버스가 먼저 1년치 잔디 표를 보여 주고, 초록 날들이 각자 트리의 자기 칸으로 날아가 3D 블록 트리가 된다. 트리는 green day 하나가 잎 하나인 3단 이상의 전나무이고, 각 날은 그 날의 단계 색 그대로 진할수록 그늘진 자리(오른쪽, 단의 아랫자락과 그 밑)에 놓인다. 빛은 왼쪽 위에서 온다. 빨강과 파랑 칸은 트리에 달린 공, 꼭대기의 노랑 칸들은 입체 별이 된다. contribution이 없던 날은 눈송이가 되어 장면 안에서 떨어져 땅에 쌓인다. 트리가 선 뒤 탭할 때마다 평면 시점(기존 픽셀 트리)과 3D 시점 사이를 부드럽게 오간다. WebGPU가 없으면 밤하늘 위의 픽셀 트리(상자 격자)와 DOM 눈이 보인다. 통계는 3초 뒤부터 한 줄씩 나타난다.

## Sub-features

- `tree-submit-button`은 `submit` 버튼으로 트리 화면에 도달한다.
- `tree-submit-enter`는 입력창에서 Enter로 같은 곳에 도달한다.
- `tree-deeplink`는 URL을 직접 열어 트리 화면이 스스로 데이터를 가져오게 한다.
- `tree-stats`는 `Total Contributions`, `Green days`, `Snowy days`, `Merry Christmas!`를 보여준다.
- `tree-render`는 잎 픽셀, 별과 장식, 줄기, 눈을 그린다.
- `tree-shape`은 green day 수에 맞춘 3~5단 전나무를 짓는다. 아래 단일수록 넓고, 줄기는 가운데 아래, 별은 꼭대기, 오너먼트는 단의 아랫자락에 있다. green day가 0이면 줄기와 별만 선다.
- `tree-shading`은 진한 날을 그늘진 칸에, 옅은 날을 빛 쪽 칸에 놓는다. 옅은 잔디뿐이면 한 톤이다. 3D의 뒤쪽 블록도 같은 규칙이다.
- `tree-intro`는 잔디 표를 보여 주고 초록 날들을 트리로 모은다. 그동안 탭은 무시된다. Reduce Motion이면 건너뛴다.
- `tree-scene`은 그 트리를 3D 블록으로 그리고, 탭하면 평면 시점(상자 격자와 칸마다 같은 색)으로, 다시 탭하면 3D로 돌아간다. WebGPU가 없으면 상자 격자가 그대로 보인다.
- `tree-ornaments`는 오너먼트를 공으로, 별을 입체 별로, 줄기를 땅까지 그리고, 평면에서는 모두 픽셀 아트의 칸으로 접는다.
- `tree-snow`는 빈 날마다 눈송이 하나를 장면 안에서 떨어뜨려 쌓고, 시점을 바꾸면 함께 움직인다.
- `tree-error`는 딥링크의 로드가 실패했을 때 `Couldn't load this tree.`와 `Go back`을 보여준다.

## How to get to it (user POV)

- 홈에서 사용자명을 입력하고 `🎄Let it snow!`를 누른다.
- 홈에서 사용자명을 입력하고 Enter를 누른다.
- `/tree?userName=<name>`을 직접 연다(공유된 링크로 들어오는 경로다).
- 트리 화면이 열리면 기다린다(`tree-intro`, `tree-snow`). 다른 사용자를 제출하면 연출이 다시 시작된다.
- 트리 화면에서 트리가 선 뒤 트리를 탭하거나, 포커스를 두고 Enter나 Space를 누른다(`tree-scene`).

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **버튼 제출.** `the button opens the tree with stats computed from GitHub's reply` 테스트. `total`이 `Total Contributions: 11`, `green`이 `Green days: 4`, `snowy`가 `Snowy days: 361`이고 `draft`가 비었는지 확인한다.
- **Enter 제출.** `Enter submits too` 테스트.
- **딥링크.** `a tree link opens on its own` 테스트가 `at "/tree?userName=octo"`로 연다.
- **1년치 트리.** `a full year draws a tree and one snowflake per day without a contribution` 테스트. 통계가 1573, 257, 108이고, 장면이 365칸의 잔디 표(`drawn.days`)에서 눈송이 108개(`drawn.flakes`)를 내리며, 20초 뒤 눈이 다 쌓였고(`drawn.snow == "settled"`) DOM 눈송이(`tree-flake-f0`)는 없는지 확인한다. `verify web --shots <dir>`가 쓰는 `web-t7-*.png`를 열어 3D 트리, 꼭대기의 입체 별, 빨강과 파랑 공, 갈색 줄기, 땅에 쌓인 눈을 확인한다.
- **등장 연출.** `the tree opens on the year's calendar, ignores taps, and gathers into a tree` 테스트. 열리자마자 `drawn.stage`가 `calendar`(7칸, 눈은 `waiting`)이고, 1.5초 뒤 `gathering`, 다시 3초 뒤 `tree`(눈은 `falling`)다. `calendar`와 `gathering`에서 탭해도 `flat`은 그대로이고, `tree`에서 탭하면 뒤집힌다.
- **Reduce Motion.** `Reduce Motion opens on the finished tree with its snow down` 테스트. 열리자마자 `tree`이고 눈송이 361개가 이미 `settled`다.
- **다른 사용자.** `another user's tree opens on its calendar again` 테스트. 트리가 선 뒤 뒤로 가서 다른 이름을 제출하면 다시 `calendar`로 시작한다.
- **live.** `bun exact.mjs agent web "type username torvalds" "tap submit" "clock data" "clock +20000" "state tree.total" "state tree.green" "state drawn" "screenshot .exact/evidence/live-tree.png"`를 실행한다. 스크린샷의 통계가 `state` 값과 같아야 한다.
- **시점 전환.** `tapping the tree turns it flat and back, and the next tree starts in 3D` 테스트. 연출이 끝나기를 기다린 뒤 `scene`을 탭할 때마다 `flat`이 뒤집히고, 평면에서 뒤로 갔다가 다시 제출한 트리는 3D(`flat == false`)로 시작한다.
- **트리 모양과 명암.** `bun test`가 `32 pass`, `0 fail`로 끝나야 한다(green day 30, 120, 250, 365일을 seed 여섯 개로, 옅은 잔디만, 8일, 0일). 눈으로는 `bun .claude/skills/verify-xmas-tree/scripts/tree-preview.ts`가 쓴 `.exact/evidence/tree-preview.png`를 읽는다. 단이 셋 이상 보이고 아래 단이 더 넓은지, 진한 칸이 오른쪽과 단 사이에 모이는지, 3D 그림에서도 단이 읽히는지 본다.
- **3D 장면의 그림.** `.claude/skills/verify-xmas-tree/scripts/scene-live.sh [githubUser]`를 실행한다. 모든 줄이 `PASS`이고 마지막 줄이 `scene-live: all PASS`여야 한다. 증거 디렉터리에서 다음을 직접 열어 본다. `9-calendar.png`(잔디 표), `10-frames/`(연출의 모든 프레임, 파일 이름에 단계), `10-gathering.png`(연출 중간), `10-intro-end.png`(연출이 끝난 첫 프레임), `6-snow-falling.png`(내리는 눈), `1-3d.png`(눈이 쌓인 3D), `2-frames/`(클릭 뒤 2.5초의 모든 프레임), `3-flat.png`(평면), `11-reduced.png`(Reduce Motion으로 연 화면), `5-no-webgpu-page.png`(WebGPU를 끈 화면).
- **장면의 숫자.** `bun exact.mjs agent web --url "/tree?userName=torvalds" "clock data" "state drawn.stage" "clock +20000" "state drawn"`이 `calendar`를 낸 뒤 `presented true`, `stage "tree"`, `blocks <n>`, `ornaments <n>`, `days <n>`, `flakes <n>`, `snow "settled"`를 출력한다(blocks는 seed에 따라 실행마다 조금 다르다. 2026-12-08 `scene-live.sh`의 torvalds 357 green days에서 blocks 3635에서 3830, ornaments 18, flakes 8).

## Gotchas

- agent의 live 구동과 진짜 브라우저는 같은 사용자에게 다른 숫자를 보일 수 있다(2026-12-08 `torvalds`: agent 2929, Chrome 3910). agent가 시계를 고정해 조회 기간이 달라지는 것으로 추정하며 확인하지 않았다. live 구동에서는 화면 숫자를 같은 실행의 `state tree` 값과만 비교한다.
- 눈송이 수와 `Snowy days`는 원본 앱처럼 `365 - green days`다. 응답이 365일이 아니면 실제 빈 날 수와 다르다. 의도된 동작이다. 실제 GitHub 응답은 대개 366일이라, 장면에서는 가장 오래된 빈 날 하나가 눈이 되지 않고 연출 초반에 사라진다. 빈 날이 눈송이보다 적으면 남는 눈송이는 캔버스 위에서 떨어진다.
- `tree-error`를 다루는 테스트는 아직 없다.
- 단 가장자리의 흔들림, 오너먼트 자리와 색, 명암의 흩뿌림은 실행마다 다른 seed에서 나온다. 같은 사용자라도 스크린샷이 픽셀 단위로 같지 않고 블록 수도 조금 다르다. 높이 12행 이하의 작은 트리는 흔들림이 없어 모양이 seed와 상관없다.
- 잎 칸 수는 green days와 같다. 오너먼트는 그 위에 green days의 5 %만큼 더한 칸이다(green day가 10일 미만이면 없다).
- 격자 크기는 트리를 따라 바뀐다. 40:55 비율에 열은 홀수, 최소 15x19다(2026-12-08 torvalds 35x48, gvanrossum 23x30, defunkt 15x19).
- 홈에서 제출하면 GitHub 조회는 한 번만 일어난다. 데이터 모듈이 사용자명별로 응답을 기억하고 트리 화면이 그것을 다시 쓴다. 같은 세션에서 같은 사용자를 다시 열면 새 contribution이 반영되지 않는다.
- fixture는 `fake-week`, `fake-year`, `active-user`, `moderate-user`, `empty-user`다. 되돌릴 것은 없다.
- 3D 장면의 블록은 `tree.ts`가 정해 `stack` 레코드로 보내고, `gpu/src/world.rs`는 받은 대로 쌓는다. 행마다 잎(오너먼트 포함)과 줄기가 이어진 구간을 가운데 열(축) 둘레로 돌린다. 축에서 dx 떨어진 칸은, 그쪽 구간 끝까지의 거리를 far라 할 때 앞뒤로 `floor(sqrt(far² - dx²))`개씩 쌓는다. 맨 앞 블록은 그 칸의 날 색이고, 나머지는 그 블록의 그늘 값이 닿는 단계 색이다. 오너먼트 칸의 블록도 잎 색이고 공은 맨 앞 블록 앞에 하나 달린다.
- 상자 격자(`boxes`)는 WebGPU가 있어도 캔버스 아래에 있고 캔버스가 그 위를 덮는다. 트리 데이터가 오면 캔버스와 함께 생기고 0.6초 뒤에 나타난다. 캔버스는 그보다 먼저(실측 약 0.1초, 6프레임) 잔디 표를 낸다. 캔버스가 첫 프레임을 내기 전(`drawn.presented`가 false)에는 캔버스가 `inert`라서 탭이 상자 격자로 간다. WebGPU가 없는 브라우저에서는 끝까지 그렇다.
- DOM 눈(`tree-flake-*`)은 캔버스가 첫 프레임을 내지 못했을 때만 있다. WebGPU가 있는 테스트와 `verify`에서는 없다.
- `scene-live.sh`는 판정 전에 상자 격자와 DOM 눈을 페이지 스타일로 숨긴다. 캔버스가 그리지 않으면 판정이 실패하게 하려는 것이다.
- 연출은 4.2초(잔디 표 1.3초, 모으기 2.9초)이고, 그동안 탭은 무시된다. 테스트에서 탭하기 전에 `clock settle`이나 `clock +5000`으로 연출을 끝낸다. `clock settle`은 연출이 끝날 때까지 시계를 진행시킨다(settle 뒤 `drawn.stage`가 `tree`임을 확인했다).
- 눈은 모으기 단계에서 빈 날이 하얗게 변하며 떨어지기 시작하고, 늦어도 연출 시작 뒤 약 17초에 다 쌓인다. 그때까지 캔버스는 프레임을 계속 그린다.
- 전환은 데모처럼 목표를 초당 4배 속도로 쫓고 그 값을 cubic ease에 넣는다. 눈에 보이는 움직임은 클릭 뒤 약 0.4초에 끝나고, 1.5초 안팎까지 1 % 미만의 픽셀이 더 바뀐다. 그 뒤로는 프레임을 그리지 않는다.
- Reduce Motion이면 전환이 즉시 끝난다. Exact가 `Surface::reduced_motion`으로 알려 준다.
- `verify web`과 `test web`은 GPU가 있는 Chrome for Testing으로 돈다. 그래서 테스트에서도 캔버스가 첫 프레임을 내고 `scene`을 탭할 수 있다. GPU가 없는 환경에서는 `scene`이 `inert`로 남아 시점 전환 테스트가 `hidden or inert`로 실패할 것으로 추정한다(확인하지 않았다).
