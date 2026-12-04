.pragma library

// Keyed, in-place sync of a ListModel to a plain JS array from the backend.
//
// Binding a ListView straight to a JS array rebuilds every delegate on each update, so no row can
// animate a change (a to-do being checked, a file being added). Syncing by key keeps delegates alive:
// changed rows get setProperty() (their bindings animate), new rows are inserted, gone rows removed,
// and the ListView's add / remove / displaced transitions play.
function sync(model, arr, key) {
    arr = arr || []
    var want = {}
    for (var i = 0; i < arr.length; ++i) {
        want[arr[i][key]] = true
    }
    for (var r = model.count - 1; r >= 0; --r) {
        if (!want[model.get(r)[key]]) {
            model.remove(r, 1)
        }
    }
    for (var j = 0; j < arr.length; ++j) {
        var row = arr[j]
        var k = row[key]
        var found = -1
        for (var m = j; m < model.count; ++m) {
            if (model.get(m)[key] === k) {
                found = m
                break
            }
        }
        if (found < 0) {
            model.insert(j, row)
            continue
        }
        if (found !== j) {
            model.move(found, j, 1)
        }
        var cur = model.get(j)
        for (var p in row) {
            if (cur[p] !== row[p]) {
                model.setProperty(j, p, row[p])
            }
        }
    }
}
