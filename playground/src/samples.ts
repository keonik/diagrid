// One small diagram per type the playground offers; the smoke test renders every one.
export const SAMPLES: Record<string, string> = {
  flowchart: `flowchart LR
  A[Start] --> B{Ready?}
  B -->|yes| C[Ship it]
  B -->|no| D[Fix]
  D --> B
`,
  class: `classDiagram
  class Animal {
    +String name
    +eat()
  }
  class Dog {
    +bark()
  }
  class Cat {
    +purr()
  }
  Animal <|-- Dog
  Animal <|-- Cat
`,
  state: `stateDiagram-v2
  [*] --> Idle
  Idle --> Running : start
  Running --> Idle : stop
  Running --> [*]
`,
  er: `erDiagram
  CUSTOMER ||--o{ ORDER : places
  ORDER ||--|{ LINE_ITEM : contains
  PRODUCT ||--o{ LINE_ITEM : "appears in"
  CUSTOMER {
    int id PK
    string name
    string email
  }
  ORDER {
    int id PK
    int customer_id FK
    date placed_at
  }
`,
  sequence: `sequenceDiagram
  Alice->>Bob: Hello
  Bob-->>Alice: Hi
  Alice->>Bob: How are you?
`,
  pie: `pie title Pets
  "Dogs" : 5
  "Cats" : 3
  "Fish" : 2
`,
  gantt: `gantt
  title Plan
  dateFormat YYYY-MM-DD
  section Build
  Task one :a1, 2024-01-01, 5d
  Task two :after a1, 3d
`,
  mindmap: `mindmap
  root((eel))
    Render
      SVG
      PNG
    Export
      Excalidraw
`,
  journey: `journey
  title A day
  section Work
    Code: 5: Me
    Test: 3: Me
`,
  timeline: `timeline
  title History
  2020 : Start
  2021 : Grow
`,
};
