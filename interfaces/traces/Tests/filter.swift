// Compile together with Sources/Capture.swift, outside the app bundle.
import Combine
import Foundation

@main
struct FilterTests {
    @MainActor static func main() throws {
        let input = #"""
        {"kind":"events","partial":false,"rows":[
          {"name":"Zulu","pid":42,"thread":913,"duration":3,"bytes":0,"module":"Engine",
           "outcome":"panic","file":"worker.rs","own":2},
          {"name":"alpha","pid":17,"duration":8,"bytes":0},
          {"name":"Beta","pid":17,"duration":8,"bytes":0,"errors":1,"own":5}
        ]}
        """#
        let model = Browser()
        let data = try JSONDecoder().decode(Capture.self, from: Data(input.utf8))
        for query in ["", "zUL", "Eng", "RKER", "PANIC", "42", "913"] {
            precondition(data.rows[0].matches(query))
        }
        precondition(!data.rows[1].matches("913"))
        precondition(!data.rows[1].matches("nil"))
        model.capture = data
        model.filter()
        precondition(model.visible == [0, 1, 2] && model.selected == 0)
        model.order = .cost
        precondition(model.visible == [1, 2, 0] && model.selected == 0)
        model.order = .own
        precondition(model.visible == [2, 0, 1])
        model.order = .name
        precondition(model.visible == [2, 0, 1])
        model.query = "17"
        precondition(model.visible == [2, 1] && model.selected == 2)
        model.errorsOnly = true
        precondition(model.visible == [2])
        model.query = "none"
        precondition(model.visible.isEmpty && model.selected == nil)
        model.selected = 99
        model.query = ""
        precondition(model.visible == [2, 0] && model.selected == 2)
        model.query = "panic"
        var publications = 0
        let observer = model.$visible.dropFirst().sink { _ in publications += 1 }
        defer { observer.cancel() }
        model.query = "panic"
        model.errorsOnly = true
        model.order = .name
        let repeats = publications
        model.open(URL(fileURLWithPath: "/dev/null"))
        guard repeats == 0 && publications == 1 else {
            print("Repeated filters: \(repeats), reset publications: \(publications - repeats)")
            exit(1)
        }
        precondition(model.visible.isEmpty && model.selected == nil && model.capture == nil)
        precondition(model.query.isEmpty && !model.errorsOnly && model.loading)
        print("Filter and reset checks passed")
    }
}
