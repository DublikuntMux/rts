use rts_base::{Command, IVec2, MapData, PlayerId, PlayerView, Rules, Sim, TILE, UnitId};

const RULES: &str = r##"(
    tile_capacity: 4,
    terrain: [(id: "grass", symbol: '.', speed_modifier: 1, color: "#00ff00")],
    units: [
        (id: "headquarters", sprite: "hq.png", size: 4, max_health: 200, radius: 1.5, speed: 0,
         building: true, footprint: 3),
        (id: "worker", sprite: "worker.png", size: 1, max_health: 30, radius: 0.25, speed: 10),
        (id: "barracks", sprite: "barracks.png", size: 4, max_health: 50, radius: 1, speed: 0,
         building: true, footprint: 2),
        (id: "soldier", sprite: "soldier.png", size: 2, max_health: 10, radius: 0.4, speed: 2,
         sight: 2, weapon: Some((range: 1.5, damage: 10, cooldown: 0.5))),
    ],
    economy: Some((
        initial: (wood: 40, gold: 40),
        worker_cost: (wood: 4, gold: 5),
        barracks_cost: (wood: 10, gold: 12),
        rifle_cost: (wood: 14, gold: 12),
        worker_ticks: 4, barracks_ticks: 5, rifle_ticks: 6, harvest_ticks: 3, carry_capacity: 8,
    )),
)"##;

/// Headquarters cover tiles (1, 2) to (3, 4) and (7, 2) to (9, 4).
fn map(extra_units: &str) -> String {
    format!(
        r#"(
    name: "Footprints",
    players: [(start: (2.5, 3.5)), (start: (8.5, 3.5))],
    tiles: ["...........", "...........", "...........", "...........", "...........",
            "...........", "..........."],
    units: [
        (kind: "headquarters", owner: 0, pos: (2.5, 3.5)),
        (kind: "headquarters", owner: 1, pos: (8.5, 3.5)),
        {extra_units}
    ],
    skirmish: Some((deposits: [
        (kind: Wood, pos: (0.5, 6.5), remaining: 50),
        (kind: Gold, pos: (10.5, 6.5), remaining: 50),
    ])),
)"#
    )
}

fn simulation(extra_units: &str) -> Sim {
    Sim::new(
        Rules::from_ron(RULES).unwrap(),
        &MapData::from_ron(&map(extra_units)).unwrap(),
    )
    .unwrap()
}

const fn center(x: i32, y: i32) -> IVec2 {
    IVec2::new(x * TILE + TILE / 2, y * TILE + TILE / 2)
}

#[test]
fn units_cannot_start_inside_a_wide_building() {
    let rules = Rules::from_ron(RULES).unwrap();
    let inside = map(r#"(kind: "worker", owner: 0, pos: (1.5, 2.5)),"#);
    assert!(Sim::new(rules.clone(), &MapData::from_ron(&inside).unwrap()).is_err());
    let beside = map(r#"(kind: "worker", owner: 0, pos: (0.5, 2.5)),"#);
    assert!(Sim::new(rules, &MapData::from_ron(&beside).unwrap()).is_ok());
}

#[test]
fn headquarters_train_beside_their_edge_and_block_every_tile() {
    let mut sim = simulation("");
    let player = PlayerId(0);
    let hq = sim.headquarters(player).unwrap();
    assert_eq!(sim.unit(hq).unwrap().pos, center(2, 3));
    sim.step_with_commands([(player, Command::TrainWorker { units: vec![hq] })]);
    for _ in 0..10 {
        sim.step();
    }
    let worker = UnitId(2);
    // The first free tile along the edge, in row-major order, is above the top-left corner.
    assert_eq!(sim.unit(worker).unwrap().pos, center(1, 1));
    // A route across the headquarters walks around all nine of its tiles.
    sim.step_with_commands([(
        player,
        Command::Move {
            units: vec![worker],
            target: center(1, 5),
        },
    )]);
    for _ in 0..80 {
        sim.step();
        let tile = rts_base::tile_of(sim.unit(worker).unwrap().pos);
        assert!(!sim.rules().footprint(sim.unit(hq).unwrap()).contains(tile));
    }
    assert_eq!(sim.unit(worker).unwrap().pos, center(1, 5));
}

#[test]
fn barracks_cover_two_by_two_tiles_and_are_built_from_any_edge() {
    let mut sim = simulation(r#"(kind: "worker", owner: 0, pos: (4.5, 0.5)),"#);
    let player = PlayerId(0);
    let worker = UnitId(2);
    // A 2×2 site centers on the tile corner nearest the target.
    let site = sim.barracks_site(center(5, 1)).unwrap();
    assert_eq!(site.origin, IVec2::new(5, 1));
    assert!(
        !sim.can_place_barracks(player, center(3, 1)),
        "overlaps the HQ"
    );
    assert!(!sim.can_place_barracks(player, center(0, 5)), "covers wood");
    assert!(sim.can_place_barracks(player, center(5, 1)));
    sim.step_with_commands([(
        player,
        Command::BuildBarracks {
            units: vec![worker],
            target: center(5, 1),
        },
    )]);
    assert!(
        !sim.can_place_barracks(player, center(6, 2)),
        "the site reserves all four tiles"
    );
    for _ in 0..40 {
        sim.step();
    }
    let (barracks, unit) = sim
        .units()
        .find(|(_, unit)| sim.rules().unit(unit.kind).id == "barracks")
        .expect("the worker finished the barracks");
    assert_eq!(unit.pos, IVec2::new(6 * TILE, 2 * TILE));
    let footprint = sim.rules().footprint(unit);
    assert_eq!(footprint.origin, IVec2::new(5, 1));
    assert!(footprint.touches(rts_base::tile_of(sim.unit(worker).unwrap().pos)));
    assert!(sim.production(barracks).is_some());
}

#[test]
fn attackers_reach_a_wide_building_from_its_corner_and_see_any_of_its_tiles() {
    // Two tiles of sight from (6, 1) reach the corner tile (7, 2), not the HQ center (8, 3).
    let mut sim = simulation(r#"(kind: "soldier", owner: 0, pos: (6.5, 1.5)),"#);
    sim.enforce_fog();
    let player = PlayerId(0);
    let enemy = sim.headquarters(PlayerId(1)).unwrap();
    let (mut knowledge, view) = PlayerView::observe(&sim, player);
    assert!(view.units().any(|(_, unit)| unit.owner == PlayerId(1)));
    let soldier = UnitId(2);
    let health = sim.unit(enemy).unwrap().health();
    sim.step_with_commands([(
        player,
        Command::Attack {
            units: vec![soldier],
            target: enemy,
        },
    )]);
    let mut volleys = knowledge.observe(&sim).volleys.len();
    for _ in 0..5 {
        sim.step();
        volleys += knowledge.observe(&sim).volleys.len();
    }
    assert!(volleys > 0, "shots at a corner-visible building are shown");
    assert_eq!(
        sim.unit(soldier).unwrap().pos,
        center(6, 1),
        "already in range"
    );
    assert!(sim.unit(enemy).unwrap().health() < health);
}

#[test]
fn attackers_walk_up_to_a_wide_building_out_of_range() {
    let mut sim = simulation(r#"(kind: "soldier", owner: 0, pos: (4.5, 6.5)),"#);
    let player = PlayerId(0);
    let enemy = sim.headquarters(PlayerId(1)).unwrap();
    let soldier = UnitId(2);
    let health = sim.unit(enemy).unwrap().health();
    sim.step_with_commands([(
        player,
        Command::Attack {
            units: vec![soldier],
            target: enemy,
        },
    )]);
    for _ in 0..200 {
        sim.step();
    }
    assert!(sim.unit(enemy).unwrap().health() < health);
}

#[test]
fn attackers_approach_through_the_tile_they_know_when_the_nearest_is_unexplored() {
    // The worker sees the corner tile (7, 2); the soldier's nearest tile (7, 4) is unexplored.
    let mut sim = simulation(
        r#"(kind: "worker", owner: 0, pos: (4.5, 0.5)),
           (kind: "soldier", owner: 0, pos: (4.5, 6.5)),"#,
    );
    sim.enforce_fog();
    let player = PlayerId(0);
    let enemy = sim.headquarters(PlayerId(1)).unwrap();
    let soldier = UnitId(3);
    let health = sim.unit(enemy).unwrap().health();
    sim.step_with_commands([(
        player,
        Command::Attack {
            units: vec![soldier],
            target: enemy,
        },
    )]);
    let hit = (0..200).any(|_| {
        sim.step();
        sim.unit(enemy).unwrap().health() < health
    });
    assert!(hit);
    assert_ne!(sim.unit(soldier).unwrap().pos, center(4, 6));
}

#[test]
fn attackers_go_around_a_building_beside_the_nearest_edge() {
    // The enemy barracks covers (5, 3) to (6, 4), the only outside approach to tile (7, 3).
    let mut sim = simulation(
        r#"(kind: "barracks", owner: 1, pos: (6.0, 4.0)),
           (kind: "soldier", owner: 0, pos: (4.5, 3.5)),"#,
    );
    let player = PlayerId(0);
    let enemy = sim.headquarters(PlayerId(1)).unwrap();
    let soldier = UnitId(3);
    let health = sim.unit(enemy).unwrap().health();
    sim.step_with_commands([(
        player,
        Command::Attack {
            units: vec![soldier],
            target: enemy,
        },
    )]);
    let hit = (0..200).any(|_| {
        sim.step();
        sim.unit(enemy).unwrap().health() < health
    });
    assert!(hit);
}

#[test]
fn attackers_replan_when_a_building_site_blocks_their_route() {
    // The enemy worker lays out a barracks over (5, 3) to (6, 4) after the soldier set off
    // toward the nearest headquarters tile (7, 3).
    let mut sim = simulation(
        r#"(kind: "soldier", owner: 0, pos: (4.5, 3.5)),
           (kind: "worker", owner: 1, pos: (5.5, 5.5)),"#,
    );
    let enemy = sim.headquarters(PlayerId(1)).unwrap();
    let soldier = UnitId(2);
    let worker = UnitId(3);
    let health = sim.unit(enemy).unwrap().health();
    sim.step_with_commands([(
        PlayerId(0),
        Command::Attack {
            units: vec![soldier],
            target: enemy,
        },
    )]);
    sim.step_with_commands([(
        PlayerId(1),
        Command::BuildBarracks {
            units: vec![worker],
            target: center(5, 3),
        },
    )]);
    assert!(
        !sim.can_place_barracks(PlayerId(0), center(5, 3)),
        "the site is laid out"
    );
    let hit = (0..200).any(|_| {
        sim.step();
        sim.unit(enemy).unwrap().health() < health
    });
    assert!(hit);
}
