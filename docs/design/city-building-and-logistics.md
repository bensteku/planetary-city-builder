# City-building and logistics

## 3. City-building and industrial design

### 3.1 Player-directed versus organic development

**DECIDED.** The city-building experience is primarily Cities: Skylines-like, with more direct control over industrial complexes.

The player explicitly lays out roads, pedestrian routes, public transit, highways, railways, power lines, pipes and other infrastructure. Major facilities such as spaceports, airports, harbors, mines, power plants and public services are intentionally placed or designed by the player.

Along accessible pathways, the player designates residential, commercial and other development zones. Development occurs autonomously according to demand, attractiveness, taxes, available resources, infrastructure, land suitability and related aggregate factors. Exact demand and growth rules are **OPEN**.

Construction and zoning should not be constrained to a rigid visible orthogonal grid. Internal raster or grid structures are entirely acceptable for algorithms and storage.

### 3.2 Procedural organic cities

The desired visual result is a varied, organic-looking science-fiction city. Building footprints and forms should follow roads, irregular parcels and terrain where reasonable.

**PROVISIONAL** development pipeline: infrastructure curves and networks → accessible land and frontage → parcel subdivision → zoning and development decisions → deterministic building configurations → visual assembly.

Prefer reusable architectural modules and shared materials over indiscriminately generating unique meshes. Procedural placement, footprint generation, geometry assembly and facade variation are separate problems. Science-fiction architecture can use elevated platforms, modular structures and other forms that accommodate awkward terrain, but unsuitable parcels must still be allowed to remain undeveloped.

A developed building should have persistent identity, location, footprint, function and enough configuration data to reproduce its appearance. Do not regenerate its identity or layout merely because it is streamed back into view.

### 3.3 Industrial complexes

**DECIDED.** Industry uses modular complexes, with optional convenience shortcuts rather than machine-by-machine factory simulation.

A steelworks, for example, may contain processing modules, storage, utility connections, freight terminals and auxiliary systems. The player can place a predefined small, medium or large steelworks, customize it, or assemble a bespoke complex. Presets must use the same underlying module and production rules as custom complexes. Reusable player blueprints are a promising future extension.

Production depends on installed modules, recipes, available inputs, workforce, utilities, capacity and other modeled constraints. Internal conveyors and individual item movement are not a core requirement. Physical layout may matter through understandable connection, adjacency or space constraints, but these rules remain **OPEN**.

## 4. Statistical simulation and selective logistics

### 4.1 Simulation philosophy

**DECIDED.** The economy is statistical and aggregate by default. Population counts, demographics, employment, inventories, production, consumption, transportation demand, network utilization and related variables are numerical state. Do not model a persistent autonomous citizen, car, packet of goods or passenger for every person, trip or unit of material.

Visual people, local cars and delivery vehicles are sampled or spawned to represent the activity calculated by the authoritative simulation. Their decorative behavior must not determine production, demand, congestion or economic success.

The cost of the simulation should scale predominantly with the number of meaningful economic entities, geographic regions, commodities, network edges and tracked services, not directly with the population or number of visible agents. Off-screen cities continue to operate; they may use reduced update frequency and aggregated batches, but camera visibility must not change economic rules. If a lower-frequency approximation is introduced, test its error and preserve consistency when returning to normal detail.

Notwithstanding the above, it may be introduced as a feature that the player can select any single visual representation of the statistical processes, e.g. a car, which will in that instant be turned into an agent with a plausible agenda, such that the player can follow around selected pedestrians, cars, planes, rockets etc.

### 4.2 Temporal resolution and transport boundaries

| Scope | Authoritative model | Presentation |
|---|---|---|
| Inside an industrial complex | Aggregate inputs, outputs, buffers and capacity | Decorative machinery and internal traffic |
| Within a city / contiguous developed area | Aggregate material transfers with elapsed delivery time and, ultimately, network constraints | Representative local vehicles; not authoritative shipments |
| Between settlements on the same planet | Individually tracked long-distance freight services or vehicles where their identity matters | Actual trains, ships, aircraft or other freight vehicles associated with the service |
| Between planets | Individually tracked spacecraft, timed journeys and cargo manifests | Actual identifiable cargo spacecraft and journeys |
| Between star systems | Individually tracked voyages with abstracted movement between systems | Strategic routes and vessel identity; exact transit presentation is open |

**DECIDED.** Local material transfer is statistical, but not instantaneous. As an initial approximation, a transfer from foundry A to factory B may arrive after a delay based on their distance. Straight-line distance is acceptable as a temporary baseline, not the desired final transport model. Ultimately, connectivity, network travel costs, capacity and potentially congestion should matter so that infrastructure design is rewarded. Avoid all-pairs route computation or per-unit pathfinding; compute and cache aggregate costs at an appropriate resolution.

Goods in transit must remain accounted for. A quantity is deducted from the sender or reserved under a defined accounting rule, exists in transit, and becomes available to the receiver at arrival. Do not create or count it twice. Batch arrivals into time buckets or equivalent compact structures when suitable.

**DECIDED.** Long-distance transport deserves individual identity and timing. A train or rocket bringing in a critical shipment should be trackable, even if ordinary local delivery trucks are decorative. A tracked transport has a stable identity, cargo, route, departure/arrival times and relevant operational state. Its position may be evaluated analytically on demand, using a route spline, orbital approximation or other inexpensive function rather than continuous physics integration. The existence and cargo of the transport are authoritative; its rendered representation is not.

The above does not preclude that even on long-distance connections statistically generated visual feedback is also used (i.e. persistent interplanetary traffic, commuters using a planetary rail- or airline etc.) where appropriate.

### 4.3 Logistics hubs and strategic depth

Freight stations, harbors, spaceports and other terminals are natural interfaces between aggregate local economies and individually tracked long-distance services. They may have storage, handling throughput, loading/unloading durations, operating costs and capacity limits.

Local logistics emphasize throughput; long-distance logistics additionally emphasize lead time, reliability, stockpiles and scheduling. A city can run out of an imported resource between deliveries even when its average supply is sufficient. Fleet size, cargo capacity and reserve inventory therefore matter.

Realistically expensive interplanetary transport is an option, not yet a fixed rule. Gravity, distance, fuel and travel time may influence costs; detailed gravitational-field integration, realistic launch windows, exact delta-v budgeting, FTL lore and player-controlled ship mechanics remain **OPEN**. The system should support simplified Newtonian or analytical approximations rather than require full astrodynamics.

### 4.4 Execution model (future)

**PROVISIONAL.** Use periodic batch updates for aggregate processes and discrete events for significant state transitions (departures, arrivals, construction completion and possibly depletion). Keep simulation time independent of render frame time. Predictable motion can be evaluated analytically. Time acceleration, pauses and long elapsed-time advancement must eventually respect event ordering and inventories. Do not implement the full scheduler during the first visual demo.

