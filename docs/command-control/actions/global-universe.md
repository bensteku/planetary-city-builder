# Global universe reconstruction action

`rebuild_global_universe` reconstructs the authoritative global catalog, starfield and active system from a caller-supplied `world_seed` and the currently installed `GlobalUniverseSettings`.

```json
{
  "schema_version": 6,
  "request_id": "world-rebuild-01",
  "action": {
    "type": "rebuild_global_universe",
    "world_seed": 731
  }
}
```

The action uses the same typed validation, queue and scene-replacement path for the `G` keyboard shortcut, `game.action` and `game.run_scenario`. A successful HTTP submission is queued; poll `game.command_status` to learn when scene replacement completes.

The active stable `SystemId` is retained when it exists in the rebuilt catalog. Otherwise the first catalog record in stable ID order becomes active. Its system scene and starfield view are rebuilt together. The sandbox clock, display scale and starfield presentation settings remain in their current resources.

The current path is synchronous. Generation can pause window updates until the catalog and starfield finish rebuilding. Exact release-mode workload costs have not been measured.
