# Contribution tree

사용자명을 제출하면 앱은 곧바로 `/tree?userName=<name>`으로 이동하고(이름이 입력창에서 바의 제목으로 난다), 거기서 GitHub의 1년치 contribution을 가져온다. WebGPU 캔버스는 답을 기다리지 않고 1년치 빈 잔디 표를 물결로 깐다. 답이 오면 초록 날이 같은 물결로 튀어나오고, 가장 바쁜 날들이 제자리에서 튀어 올라 오너먼트 공이 되고, 잔디 표가 바 바로 밑으로 올라가 하늘이 되는 동안 초록 날들이 자기 칸으로 떨어져 3D 블록 트리가 된다. 트리는 green day 하나가 잎 하나인 3~5단 전나무이고, 각 날은 그 날의 단계 색 그대로 진할수록 그늘진 자리에 놓인다. 하늘에 남은 빈 날은 작은 큐브 13개로 된 눈 결정으로 풀려 바람을 타고 내리고, 트리와 땅에 닿으면 알갱이로 흩어져 쌓인다. 트리가 선 뒤 캔버스를 탭하면 그 자리에서 눈송이 6개가 내린다. 바에는 `@<name>`과 contribution 총합 하나만 있다. green day와 빈 날은 장면이 보여 준다.

## Sub-features

- `tree-submit-button`은 `submit` 버튼으로 트리 화면에 도달한다.
- `tree-submit-enter`는 입력창에서 Enter로 같은 곳에 도달한다.
- `tree-deeplink`는 URL을 직접 열어 트리 화면이 스스로 데이터를 가져오게 한다.
- `tree-bar`는 바의 제목에 `@<name>`을, 부제에 `<총합> contributions`(천 단위 쉼표)를 보여 준다. 제목은 데이터 전에 나오고, 부제는 장면이 있으면 잔디 표가 들릴 때(`gathering`) 캡션에서 날아오고 없으면 데이터가 온 뒤에 나온다.
- `tree-shape`은 green day 수에 맞춘 3~5단 전나무를 짓는다. 아래 단일수록 넓고, 줄기는 가운데 아래, 별은 꼭대기, 오너먼트는 단의 아랫자락에 있다. green day가 0이면 줄기와 별만 선다.
- `tree-shading`은 진한 날을 그늘진 칸에, 옅은 날을 빛 쪽 칸에 놓는다. 3D의 뒤쪽 블록도 같은 규칙이다.
- `tree-intro`는 잔디 표 깔기(`calendar`, 답을 기다리는 동안 계속), 초록 날과 오너먼트 튀어 오르기(`highlight`, green day가 없으면 건너뛴다), 모으기(`gathering`, 평면 시점이면 잔디 표가 정면 그대로 바 밑으로 올라간다)를 거쳐 `tree`가 된다. 그동안의 탭과 끌기는 무시되고 연출은 끊기지 않는다. Reduce Motion이면 눈까지 쌓이고 전구가 다 켜진 트리로 바로 시작한다.
- `tree-scene`은 트리를 3D 블록으로 그리고, 오너먼트를 공으로, 별을 입체 별로, 줄기를 땅까지 그린다.
- `tree-ground`는 트리가 서는 마인크래프트 같은 블록 지형이다. 눈이 쌓일 수 있는 자리를 그대로 덮어 땅의 가장자리가 곧 눈의 가장자리이고, 트리 둘레는 평평하며 그 밖은 0~3칸의 언덕이 한 칸씩 계단으로 오른다. 기둥은 풀 윗면과 풀 테두리, 그 밑의 흙이고, 앞쪽 두 가장자리에 흙의 단면이 보인다. 지형은 장면마다 다르다. 모으기에서 줄기 밑부터 바깥쪽으로 솟고, 시점을 눕히면 사라지지 않고 언덕째 이어져서, 흙이 화면 아래까지 깊어지며 정면에서 보이는 면이 칸(언덕마다 풀 칸, 그 아래 흙 칸)이 된다. 트리 앞의 언덕은 2D에서 줄기 밑동을 가리고, 땅 위의 눈은 땅과 함께 움직인다.
- `tree-lights`는 트리가 다 서고 별이 들어선 뒤 크라운 겉을 나선으로 감는 전구 줄을 별 밑에서부터 하나씩 켠다. 켜진 뒤에는 움직이지 않고, 3D에서 보이는 전구가 줄기 양쪽에 고르게 있다. 2D에서는 앞쪽 전구만 칸 위의 점으로 남는다. Reduce Motion이면 처음부터 다 켜져 있고, green day가 없으면 전구가 없다.
- `tree-snow`는 `365 - green days`개의 눈송이를 하늘에서 내려 쌓는다. 눈송이는 떨어지며 보는 쪽 깊이로 흘러 땅의 끝까지 고루 내린다.
- `tree-tap-snow`는 `tree` 단계에서 탭하거나 Enter를 누르면 눈송이 6개를 더한다. 탭의 눈은 손을 뗄 때 풀린다. 0.3초 넘게 움직이지 않고 누르면(길게 누르기) 그때 6개를 더하고 손을 뗄 때까지 0.08초마다 하나씩 더하며, 그 뒤로 끌면 풀리는 자리가 손가락을 따라가고 시점은 그대로다. 총량 한도는 없다. 덮인 눈은 굳고, 너무 높은 더미는 밑에서부터 녹는다.
- `tree-mode`는 끌어서 바꾸는 2D/3D 시점이다. 버튼은 없다. `tree` 단계에서 캔버스를 0.3초가 지나기 전에 10포인트 넘게 위아래로 끌면, 시점이 손가락을 따라 3D와 평면 사이에 서고 손가락이 멈추면 거기 멈춘다(캔버스 높이의 0.4가 한 바퀴). 손을 떼면 가까운 끝으로, 빠르게 튕겼으면 튕긴 쪽 끝으로 간다. 끝 사이에 멈춰 있는 일은 없다. 끄는 동안과 그 뒤에 눈은 내리지 않는다. 평면이 된 장면은 그대로 2D이고(상자 격자로 넘어가지 않는다), 연출과 눈은 같은 결정과 알갱이로 이어진다. 2D에서 탭하면 그 자리에 눈이 내린다. Reduce Motion이면 끄는 동안은 따라가고 손을 떼면 바로 끝에 선다.
- `tree-error`는 로드가 실패했을 때 장면 자리에 `Couldn't load this tree`와 `Go back`(`tree-error-back`)을 보여 주고, 구석의 공유를 끈다.

## How to get to it (user POV)

- 홈에서 사용자명을 입력하고 `Let it snow`를 누르거나 Enter를 누른다.
- `/tree?userName=<name>`을 직접 연다(공유된 링크로 들어오는 경로다).
- 트리 화면이 열리면 기다린다(`tree-intro`, `tree-snow`). 다른 사용자를 제출하면 연출이 다시 시작된다.
- 트리가 선 뒤 캔버스를 탭하거나 길게 누르거나, 포커스를 두고 Enter를 누른다(`tree-tap-snow`).
- 트리가 선 뒤 캔버스를 위아래로 끈다(`tree-mode`).

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

테스트는 모두 `bun exact.mjs verify web --shots <dir>` 한 번으로 돈다. 하나만 돌리려면 `bun exact.mjs test web --only "<테스트 이름>"`을 쓴다.

- **버튼 제출.** `the button opens the tree under the user's name at once, then their year's total` 테스트. 제출 10ms 뒤 `title`이 `@octo`이고, 잔디 표가 들린 뒤 `total`이 `11 contributions`이며 `draft`가 비었다. 이름이 입력창에서 제목으로 나는 모습은 `"clock data" "clock +2500" "type username octocat" "tap submit" "screenshot .exact/evidence/fly.png over 600 every 60"`의 프레임으로 본다.
- **Enter 제출.** `Enter submits too` 테스트.
- **딥링크.** `a tree link opens on its own` 테스트가 `at "/tree?userName=octo"`로 열고 `title`과 `total`을 확인한다.
- **WebGPU 없는 연출.** `without WebGPU the calendar's boxes lay down, pop, then gather into the box tree` 테스트. 캔버스가 없고 `days`와 캡션이 있으며, 1초에 `popping`, 2초에 `gathered`와 부제, 4.5초에 `treeBoxes`이고 캡션이 없다.
- **캡션.** `a caption on the calendar says it is loading, then counts the year, and its count flies into the bar as the calendar lifts` 테스트. 응답을 잡아 둔 동안 `caption-status`가 `Loading contributions`이고 `total`이 없다. 응답 뒤 `11 contributions in the last year`와 `caption-count`가 있고, `gathering`에서 `total`이 생기고 `caption-count`가 없다. 날아가는 모습은 `"clock data" "clock +2500" "type username torvalds" "tap submit" "clock data" "clock +4650" "screenshot .exact/evidence/caption/landing.png over 700 every 70"`의 프레임으로 본다(2026-12-09 확인: 숫자가 잔디 표 위에서 바의 부제 자리로 날고, ` in the last year`는 제자리에서 사라진다).
- **실패의 교차 페이드.** `--url "/tree?userName=no--such--user" "hold fetch https://api.github.com/graphql" "reload" "clock +1500" "release fetch https://api.github.com/graphql" "screenshot .exact/evidence/audit/error.png over 600 every 60"`. 잔디 표와 캡션이 옅어지며 사라지고 오류가 그 자리에 옅게 나타나야 한다(2026-12-09 확인). `reload` 없이 `hold`하면 첫 조회가 이미 끝나 있다.
- **1년치 트리와 눈.** `a full year draws a tree and one snowflake per day without a contribution` 테스트. `total`이 `1,573 contributions`이고, `drawn.days`가 365, `drawn.flakes`가 108(빈 날)이다. 40초 뒤 `drawn.snow`가 `settled`, `drawn.grains`가 108 x 13 = 1404, `drawn.perched`가 1 이상이고 `drawn.view`가 `3d`다. 끝 화면 `web-t9-*.png`를 열어 3D 트리, 입체 별, 공, 줄기, 트리와 땅에 쌓인 눈을 본다.
- **등장 연출.** 다음 세 테스트가 단계를 단언한다.
  - `while GitHub answers, the scene lays the year's calendar down and waits, and the answer pops its days from there`: GitHub 요청을 `hold fetch`로 잡아 두면 장면이 366칸의 빈 잔디 표(`blocks` 0)로 3초 넘게 `calendar`에 머물고, 놓아 주면 응답의 365칸이 되어 곧 `highlight`, 1.5초 뒤 `gathering`이 된다.
  - `the tree opens on the year's calendar and gathers into a tree`: 딥링크는 0.12초 뒤 장면이 열린다. `calendar`(365칸, 눈 `waiting`)에서 시작해 2.7초 뒤 `gathering`, 다시 5초 뒤 `tree`(눈 `falling`)가 된다.
  - `a green day lights up as an ornament between the calendar and the gathering`: 1.5초 뒤 `highlight`이고 오너먼트가 1개다. 물결과 튀기의 모양은 `cargo test`의 `the_calendar_lays_itself_down_in_a_wave_then_its_green_days_pop_one_at_a_time`, `each_green_day_kicks_out_on_its_own_and_settles_back_before_the_calendar_lifts`(1.8배와 번쩍임, 3D에서는 1.2칸 점프와 블록 두께), `intro::tests`의 `the_calendar_lays_down_in_a_wave_then_its_green_days_and_balls_pop_one_at_a_time`(다 깔린 뒤 0.1초, 초록 50/150/300일의 박자 0.03/0.012/0.006초와 튀기 길이), `the_biggest_day_pops_into_its_ball_in_place_once_the_green_days_have_while_the_rest_wait`(공 1.6배), `in_the_flat_view_the_calendar_slides_up_face_on_to_lie_under_the_bar`가 잰다. 하늘의 먼 끝이 앱이 잰 바 바로 밑(390x844에서 70px)에 오는지는 `the_sky_lies_right_under_the_bar_where_the_app_measured_it`이 잰다. 눈으로는 `"hold fetch https://api.github.com/graphql" "type username torvalds" "tap submit" "screenshot .exact/evidence/lay.png over 1400 every 100" "release fetch https://api.github.com/graphql" "clock data" "screenshot .exact/evidence/pops.png over 2400 every 150"`의 프레임으로 본다.
  - `a year without a green day goes from its calendar straight to gathering`: green day가 없으면 `highlight` 없이 `gathering`으로 간다.
- **전구.** `a full year draws a tree and one snowflake per day without a contribution` 테스트가 `drawn.lights` 20 이상을, `a year without a green day goes from its calendar straight to gathering` 테스트가 0을 확인한다. 모양, 켜지는 순서와 시각, 좌우 균형, 2D, Reduce Motion은 `cargo test`의 `the_lights_wind_down_round_the_crown_just_outside_it_from_under_the_star`, `the_lights_come_on_one_by_one_from_the_top_once_the_star_has_spun_in_then_all_is_still`, `seen_in_3d_the_string_shows_as_much_on_either_side_of_the_trunk`, `seen_flat_the_bulbs_facing_the_viewer_stay_as_dots_on_the_tree_and_the_rest_fold_away`, `under_reduce_motion_every_bulb_is_on_from_the_first_frame_and_the_record_counts_them`가 본다. 측정값은 `cargo test … --release light either_side -- --nocapture`로 본다(fixture의 테스트 시계로 별 8.15초, 첫 전구 8.16초, 마지막 9.66초, 그 뒤 전구는 정지). live에서는 `"clock data" "clock +8000" "screenshot <png> over 2200 every 110"`의 프레임에서 별이 멈춘 뒤 전구가 위에서부터 켜지는지 본다(2026-12-09 torvalds: 별 9.10초에 정지, 첫 전구 9.21초, 맨 아래 단 약 10.1초).
- **Reduce Motion.** `Reduce Motion opens on the finished tree with its snow down` 테스트. 열리자마자 `tree`이고 눈송이 361개가 `settled`다. 탭한 눈도 바로 쌓인다(`grains` 4693에서 4771).
- **탭한 눈.** `tapping the standing tree lets more snow fall on it, and the total stays` 테스트(잔디 표에서의 탭은 무시되고, 트리에서의 탭은 `dropped` 6, 총합은 그대로), `a long press on the standing tree lets snow fall until it lifts, and dragging after it sweeps the snow along, not the view` 테스트(0.6초 누른 뒤 0.8초 동안 300포인트 아래로 끌면 `dropped` 15 이상, 끄는 동안과 그 뒤에 `view`는 `3d`), `Enter on the tree lets snow fall too` 테스트.
- **다른 사용자.** `another user's tree opens on its calendar again` 테스트. 트리가 선 뒤 뒤로 가서 다른 이름을 제출하면 다시 `calendar`로 시작한다.
- **트리 모양과 명암.** `bun test`가 `38 pass`, `0 fail`로 끝나야 한다.
- **땅.** `cargo test`의 `the_ground_is_blocks_over_just_where_snow_can_lie_level_under_the_tree_and_hilly_beyond`(세 fixture, seed 둘: 눈 상자 밖에 땅이 없고 안의 모든 칸에 땅이 있다, 높이 0~3칸, 이웃 차 1칸 이하, 트리 밑 평평, 줄기 발이 땅 위, seed가 다르면 지형도 다르다), `no_hill_hides_the_trunk_or_the_lowest_leaves_from_the_3d_view`, `a_tap_on_the_ground_s_hills_or_its_cut_edge_snows_there_and_never_into_the_ground`(앞쪽 가장자리 기둥의 윗면과 단면을 누르면 그 기둥이나 옆 기둥에 눈이 내리고, 땅 속이나 땅 밖에 알갱이가 없다), `the_ground_rises_from_the_trunk_s_foot_as_the_tree_gathers_and_folds_away_flat`, `terrain::tests`가 잰다. 눈으로는 `"prefer prefers-reduced-motion reduce" "clock data" "clock +3000" "screenshot <png>" "tap scene drag 0 250 from 195 250 press 20 over 200 hold 100" "clock +100" "screenshot <png>"`로 3D와 2D를 보고, 솟는 모습은 Drive 절 첫 명령의 `intro.png.frames/`에서 `gathering` 끝 무렵 프레임으로 본다. 단면과 언덕을 누르는 것은 `"clock data" "clock +40000" "tap scene down at 180 830" "tap up" "screenshot <png> over 2400 every 200"`처럼 끝 화면에서 고른 좌표로 한다(2026-12-09 gvanrossum, 420x900: 앞 단면과 계단 위에 눈이 내렸다).
- **눈의 움직임.** `verify`의 `rust (contiribution-xmas-tree-gpu): clean`이 `gpu/`의 `cargo test`를 포함한다. 측정값을 보려면 `cargo test --manifest-path .exact/gpu/Cargo.toml -p contiribution-xmas-tree-gpu --release snow_on_the_tree -- --nocapture`를 실행한다(약 30초).
- **끌어서 바꾸는 시점.** `once the tree stands, a drag up or down tilts it between 3D and flat as far as it goes, lands at an end, lets no snow fall, and a tap snows in 2D too` 테스트. 트리가 선 뒤 120포인트 끌어 0.4초 잡고 있으면(길게 누르기 시간을 넘겨도) 그동안 `turning`이고, 떼면 `3d`로 돌아가며 `dropped`는 0이다. 250포인트 끌어 떼면 `flat`이고 `stage`는 `tree`, 눈은 `falling` 그대로다. 2D에서 탭하면 `dropped`가 6이다. 80포인트를 50ms에 위로 튕기면 평면이 더 가까워도 `3d`로 가고, 40초 뒤 알갱이는 4693개에 탭한 6송이(78개)를 더한 4771개다. `a drag during the intro neither tilts the view nor lets snow fall, and the intro goes on to the tree` 테스트는 `calendar`와 `gathering`에서 끌어도 `view`가 `3d`이고 연출이 `tree`까지 가는지 본다. Reduce Motion 테스트는 끄는 동안 `turning`이고 떼자마자 `flat`인지 본다. 반쯤 잡은 모습과 뗀 뒤의 프레임은 SKILL.md Drive 절의 끌기 명령으로 본다. 같은 숫자를 `cargo test`의 `gesture::tests`와 `tree_scene::tests`(끌기, 튕기기, 탭, 길게 누르기, 연출, Reduce Motion), `home_scene::tests`(홈의 `drag`/`release` 메시지)가 잰다.
- **로드 실패.** `a tree that fails to load says so in the scene's place and goes back from there` 테스트가 `fail source loadTree`로 실패를 만들고, `scene`이 없고 `share`가 꺼져 있고 `tree-error-back`이 홈으로 돌아가는지 확인한다. 끝 화면은 홈이므로 실패 화면은 `bun exact.mjs agent web --url "/tree?userName=octo" --fail-fetch https://api.github.com "clock data" tree "screenshot .exact/evidence/fail.png"`로 본다. 트리에 `"Couldn't load this tree"`와 `tree-error-back`이 있어야 한다. 토큰 없이 된다(2026-12-08 확인).
- **live 확인 기록.** 2026-12-08 torvalds: 프레임 29장에 잔디 표, 오너먼트, 하늘, 모이는 트리, 별이 순서대로 찍혔고, `clock +40000` 뒤 `snow`가 `settled`, `tree.total`이 2929였다.
- **live.** 실제 사용자의 연출과 장면은 SKILL.md의 Drive 절 첫 명령으로 본다. `intro.png.frames/`에서 잔디 표, 튀어 오르는 오너먼트, 하늘로 올라가는 표, 3D 트리로 이어지는지 보고, `tree.png` 바의 총합이 같은 실행의 `state tree.total`과 같은지 본다. 탭한 자리의 눈은 `"tap scene down at <x> <y>" "tap up" "screenshot <png> over 2000 every 100"`으로 그 점 둘레에 눈이 나타나는지 본다.

## Gotchas

- 눈송이 수는 원본 앱처럼 `365 - green days`다. 실제 GitHub 응답은 대개 366일이라, 장면에서는 가장 오래된 빈 날 하나가 눈이 되지 않고 사라진다.
- 땅의 지형과 풀빛 무리는 장면 문자열의 해시를 seed로 쓴다. 장면이 바뀌면(사용자, 날짜, 색) 지형도 바뀌지만, agent의 시계는 결정적이라 같은 빌드로 같은 사용자를 열면 같은 지형이 나온다(2026-12-09 gvanrossum 두 실행이 같았다). 여러 지형을 보려면 다른 사용자를 연다.
- 1년치 눈이 땅 전체에 퍼지므로 트리 위에 앉는 몫(`drawn.perched`)은 하늘 밑 띠로 내리던 때보다 적다(절반 fixture 74%에서 36%, live gvanrossum 2651에서 약 1000~1300).
- 단 가장자리의 흔들림, 오너먼트 자리와 색, 명암의 흩뿌림은 실행마다 다른 seed에서 나온다. 같은 사용자라도 스크린샷이 픽셀 단위로 같지 않고 `blocks`도 조금 다르다. 스크린샷 diff로 회귀를 판정하지 않는다.
- 오너먼트는 green day 9개에 하나다(내림, 잎이 있으면 최소 1개). green day를 그해 순서로 그 수만큼 같은 구간으로 나누고 구간마다 seed가 하루를 고른다(`tree.ts`의 `roles`, `tree.test.ts`의 `its ornaments are one green day in each ninth of them through the year, picked by the seed`). 잎 수와 오너먼트 수를 더하면 green days다. fixture의 오너먼트는 full 39개(green 356), half 16개(148), sparse 2개(25)다.
- 홈에서 제출하면 GitHub 조회는 한 번만 일어난다. 데이터 모듈이 사용자명별로 응답을 기억한다. 같은 세션에서 같은 사용자를 다시 열면 새 contribution이 반영되지 않는다.
- WebGPU가 있으면 상자 격자(`boxes`)와 DOM 눈(`tree-flake-*`)은 장면이 5초 안에 첫 프레임을 내지 못했을 때(`sceneGaveUp`)만 마운트된다. `with WebGPU the box grid and its snow never paint while the scene draws, on a link and on a second visit` 테스트가 이것을 확인한다. 캔버스가 첫 프레임을 내기 전(`drawn.presented`가 false)에는 캔버스가 `inert`라서 탭이 그 밑으로 간다. Exact의 구동에는 늘 WebGPU가 있어서 장면이 실패하는 경로는 검증되지 않는다. WebGPU가 없는 경로는 `modules/web/index.js`의 `gpu:`를 잠시 `false`로 바꿔 agent로 본다(되돌린다).
- 잔디 표는 GitHub의 비율(칸 10, 간격 13, 모서리 칸의 1/5)이고, 53주가 격자 너비의 양쪽 1/30 안을 채운다. 장면은 간격을 정수 기기 픽셀로 내린다. `cargo test`의 `on_a_canvas_its_squares_and_gaps_are_whole_pixels_as_large_as_the_width_allows`가 1x, 2x, 3x에서 6/5, 13/10, 20/15를 확인한다. 390x844(1x)에서 agent로 찍으면 칸 5px, 간격 6px, 폭 317px이다.
- 눈의 단위는 장면마다 다르다. 꽉 찬 해는 칸당 5단계, 절반은 6, 드문 해는 9이고(`a_smaller_tree_lays_its_snow_finer_so_a_crystal_looks_about_as_large_as_on_the_home`), 결정은 390pt 폰에서 어느 해든 약 15~21pt다.
- 등장 연출은 실측 약 7초이고 그 뒤 전구가 약 1.9초 동안 켜진다. 1년치 눈은 트리가 선 뒤 실측 18~24초에 다 쌓인다. 빈 날이 많은 해는 더 걸리므로 `clock +40000` 뒤 `state drawn.snow`가 `settled`인지 보고, 아니면 `clock +<ms>`를 더 넣는다. `clock until state`는 시계를 멈춘 채 기다려서 여기에 맞지 않는다(2026-12-08 torvalds에서 60초 동안 `falling`에 머물렀다).
- 테스트 끝 화면은 그 테스트가 멈춘 순간이다. 연출 테스트(`web-t10`~`web-t12`)의 끝 화면은 연출 중이거나 눈이 내리는 중이다. 다 쌓인 트리는 `web-t9`, `web-t13`을 본다.
- 테스트의 `fail fetch "https://api.github.com"`은 파일 첫 줄의 `answer fetch`가 먼저 답해서 로드를 실패시키지 못했다(2026-12-08). 실패 테스트는 `fail source loadTree`를 쓴다. `verify`는 이 실패를 테스트가 만든 것으로 세고 finding으로 치지 않는다.
- fixture는 `fake-quiet-year`, `fake-year`, `fake-empty-year`, `active-user`, `moderate-user`, `empty-user`다. 되돌릴 것은 없다.
