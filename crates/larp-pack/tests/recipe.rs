//! A pack another version made is brought up to date, not made again: only the programs whose lines differ, as long as the first line stays.

/// `TEQUILA_TEST_RECIPE`: a recipe a released version wrote beside its pack (`render.pack.from`).
#[test]
#[ignore = "needs the recipe of a pack a released version made"]
fn a_released_pack_keeps_all_but_a_few_programs() {
    let kept = std::fs::read_to_string(std::env::var_os("TEQUILA_TEST_RECIPE").expect("TEQUILA_TEST_RECIPE")).unwrap();
    let (head, before) = kept.split_once('\n').unwrap();
    let now = larp_pack::recipe(head.split(' ').nth(1).unwrap().parse().unwrap());
    assert_eq!(before.lines().next(), now.lines().next(), "every program would be made again");
    let lines = |text: &str| text.lines().skip(1).map(str::to_owned).collect::<std::collections::HashSet<_>>();
    let (before, now) = (lines(before), lines(&now));
    let mut again = before.symmetric_difference(&now).map(|l| l.split(' ').next().unwrap().to_owned()).collect::<Vec<_>>();
    again.sort();
    again.dedup();
    println!("made again: {again:?}");
    assert!(again.len() <= 12, "{again:?}");
}
