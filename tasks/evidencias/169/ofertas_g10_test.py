import unittest

from inventario_a2 import binder_names
from ofertas_g10 import project, resolve, with_consumers
from service_inventory import binder


def component(owner, names):
    return dict(component=owner, nomes_binder=names, classe_responsabilidade="sob demanda")


class Offers(unittest.TestCase):
    def test_dots_in_literals_survive_the_source_inventory(self):
        src = ('ServiceManager.addService("telephony.registry", binder); '
               'publishBinderService(Context.WINDOW_SERVICE, w); '
               'publishBinderService(SERVICE_NAME, b);')
        self.assertEqual(binder_names(src), ["SERVICE_NAME", "WINDOW_SERVICE", "telephony.registry"])

    def test_symbols_are_scoped_to_the_publisher(self):
        rows = [component("A", "SERVICE_NAME;alpha"), component("B", "SERVICE_NAME")]
        self.assertEqual(list(project(rows, [dict(offers=[])])), [
            ("A", "SERVICE_NAME", "símbolo", "-", "-", "-"),
            ("A", "alpha", "nome", 0, 0, 0),
            ("B", "SERVICE_NAME", "símbolo", "-", "-", "-"),
        ])

    def test_reviewed_publications_resolve_per_class_and_preserve_aliases(self):
        rows = [component("A", "SERVICE_NAME"), component("B", "SERVICE_NAME")]
        pubs = [dict(component=owner, simbolo_b2=key, binder=name) for owner, key, name in
                [("A", "SERVICE_NAME", "one"), ("A", "-", "extra"), ("B", "SERVICE_NAME", "two")]]
        self.assertEqual(list(resolve(rows, pubs)), [component("A", "one;extra"), component("B", "two")])
        with self.assertRaises(ValueError):
            list(resolve(rows, pubs + pubs))

    def test_offer_is_distinct_from_first_dispatch_per_consumer(self):
        lines = ["binder-offer us=1 pid=8 name=alpha", "binder-offer us=2 pid=8 name=beta"]
        calls = [f"binder-first us=5 pid={pid} role=peer name=beta code={code} since_offer_us=3"
                 for pid, code in [(9, 1), (9, 2), (10, 1)]]
        launch = dict(offers=binder(lines + calls, 9))
        self.assertEqual(list(project([component("A", "alpha;beta")], [launch])), [
            ("A", "alpha", "nome", 1, 0, 0),
            ("A", "beta", "nome", 1, 1, 1),
        ])
        with self.assertRaises(ValueError):
            binder(calls, 9)

    def test_static_dependencies_are_scoped_to_the_class(self):
        rows = [("a.Owner", "one"), ("a.Owner", "two"), ("SystemServer.java:direct", "direct")]
        owner = dict(component="a.Owner", dependentes_iniciados="Client")
        client = dict(component="b.Client", iniciado_b55="sim", local_deps="Owner", binder_deps="-")
        linked = list(with_consumers(rows, [owner, client]))
        self.assertEqual([r[-1] for r in linked], ["Client", "Client", "?"])
        for invalid in ([owner, client, dict(component="c.Client")],
                        [owner, dict(client, local_deps="-")], [owner, dict(client, iniciado_b55="?")]):
            with self.assertRaises(ValueError):
                list(with_consumers(rows, invalid))

    def test_ambiguous_owner_or_generation_fails(self):
        row = component("A", "alpha")
        with self.assertRaises(ValueError):
            list(project([row, component("B", "alpha")], []))
        launch = dict(generation="test", offers=[dict(name="alpha")] * 2)
        with self.assertRaises(ValueError):
            list(project([row], [launch]))


if __name__ == "__main__":
    unittest.main()
